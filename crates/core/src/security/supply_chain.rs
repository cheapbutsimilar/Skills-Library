//! 엔진 3: 공급망 (원본 `engines/supply-chain.ts`).
//! 설치·빌드 때 저절로 실행되는 모든 것과, 의존성 속임수(타이포스쿼팅, 레지스트리 밖 출처).

use super::files::REQUIREMENTS;
use super::json::{self, Json};
use super::re::{first_match, rx, test, up_to_last, Lazy, Spec, LINE_LEAD};
use super::sandbox_escape::reports_chmod_chain;
use super::tables::{
    BENIGN_HOOK_COMMANDS, BUILD_SCRIPT_PATTERNS, DANGEROUS_HOOK_PATTERNS, EGRESS_DESTINATIONS, KNOWN_LEGIT_NPM,
    KNOWN_LEGIT_PYPI, NETWORK_CALLS, PIPE_TO_SHELL, PIPE_TO_SHELL_VARIANTS, POPULAR_NPM, POPULAR_NPM_SCOPES, POPULAR_PYPI, REVERSE_SHELL,
    SENSITIVE_SOURCES, SETUP_PY_CMDCLASS, SETUP_PY_RISKY, WORKFLOW_PATTERNS,
};
use super::text::{edit_distance, js_trim, line_of, snip, utf16_len, utf16_slice};
use super::{Category, Engine, FileKind, Match, Registry, Rule, ScanContext, ScanFile, Severity};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

/// 사용자가 시키지 않아도 `npm install` 때 실행되는 npm 생명주기 스크립트.
pub const INSTALL_HOOKS: [&str; 4] = ["preinstall", "install", "postinstall", "prepare"];

/// package.json에서 룰이 보는 부분만 뽑은 것.
#[derive(Debug, Default)]
pub struct PackageJson {
    name: Option<String>,
    /// 문자열 값인 스크립트만 (문서 순서).
    scripts: Vec<(String, String)>,
    /// dependencies → devDependencies → optionalDependencies → peerDependencies 순서의 (이름, 버전 표기).
    deps: Vec<(String, String)>,
}

fn parse_package_json(file: &ScanFile) -> Option<&PackageJson> {
    if file.base != "package.json" {
        return None;
    }
    file.package_json
        .get_or_init(|| {
            let value = json::parse(&file.content)?;
            if !matches!(value, Json::Object(_)) {
                return None;
            }
            let mut pkg = PackageJson { name: value.get("name").and_then(Json::as_str).map(str::to_string), ..Default::default() };
            if let Some(scripts) = value.get("scripts") {
                for (k, v) in scripts.entries() {
                    if let Some(s) = v.as_str() {
                        pkg.scripts.push((k, s.to_string()));
                    }
                }
            }
            for group in ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies"] {
                if let Some(deps) = value.get(group) {
                    for (name, spec) in deps.entries() {
                        pkg.deps.push((name, spec.as_str().unwrap_or("").to_string()));
                    }
                }
            }
            Some(pkg)
        })
        .as_ref()
}

fn line_of_key(file: &ScanFile, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\"");
    file.lines().position(|l| l.contains(&needle)).map(|i| i as u32 + 1)
}

fn script<'a>(scripts: &'a [(String, String)], name: &str) -> Option<&'a str> {
    scripts.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// 생명주기 훅 하나를 펼칠 때 쓰는 공통 한도. 신뢰할 수 없는 매니페스트가 우리 일을 좌우하면 안 돼요.
pub const MAX_COMMANDS: usize = 256;
pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_DEPTH: usize = 16;

#[derive(Debug, Default)]
pub struct Expansion {
    /// 완전히 펼친 명령 조각 (실행 순서).
    pub parts: Vec<String>,
    /// 스크립트가 (직접 또는 다른 스크립트를 거쳐) 자기 자신을 가리켜요.
    pub cyclic: bool,
    /// 명령 수·바이트·깊이 한도를 다 써서 `parts`가 완전하지 않아요.
    pub truncated: bool,
}

static SCRIPT_ALIAS: Lazy =
    LazyLock::new(|| rx(r"^(?:npm|pnpm|yarn|bun)(?: run(?:-script)?)? ([\w:.-]+)(?: --.*)?$", ""));

/// `&&`, `||`, `;`에서 나눠요 (`split(/&&|\|\||;/)`).
fn split_commands(text: &str) -> Vec<&str> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < b.len() {
        let sep = if b[i] == b';' {
            1
        } else if i + 1 < b.len() && ((b[i] == b'&' && b[i + 1] == b'&') || (b[i] == b'|' && b[i + 1] == b'|')) {
            2
        } else {
            0
        };
        if sep > 0 {
            out.push(&text[start..i]);
            i += sep;
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(&text[start..]);
    out
}

struct Expander<'a> {
    scripts: &'a [(String, String)],
    result: Expansion,
    expanded: Vec<String>,
    stack: Vec<String>,
    bytes: usize,
}

impl Expander<'_> {
    fn push(&mut self, part: &str) -> bool {
        let len = utf16_len(part);
        if self.result.parts.len() >= MAX_COMMANDS || self.bytes + len > MAX_BYTES {
            self.result.truncated = true;
            return false;
        }
        self.bytes += len;
        self.result.parts.push(part.to_string());
        true
    }

    fn walk(&mut self, cmd: &str, depth: usize) {
        // 나눌 글의 길이를 제한해서, 몇 MB짜리 스크립트 한 줄이 검사를 차지하지 못하게 해요.
        let text = if utf16_len(cmd) > MAX_BYTES { utf16_slice(cmd, 0, MAX_BYTES) } else { cmd };
        if text.len() < cmd.len() {
            self.result.truncated = true;
        }
        for raw in split_commands(text) {
            if self.result.truncated {
                return;
            }
            let part = js_trim(raw);
            let name = SCRIPT_ALIAS.find(part).and_then(|m| m.group(1)).map(|r| &part[r]);
            let target = name.and_then(|n| script(self.scripts, n));
            let (Some(name), Some(target)) = (name, target) else {
                if !self.push(part) {
                    return;
                }
                continue;
            };
            if self.stack.iter().any(|s| s == name) {
                self.result.cyclic = true;
                if !self.push(part) {
                    return;
                }
                continue;
            }
            if self.expanded.iter().any(|s| s == name) {
                // 이미 한 번 펼쳤어요. 내용은 `parts`에 있으니 참조만 남겨요.
                if !self.push(part) {
                    return;
                }
                continue;
            }
            if depth >= MAX_DEPTH {
                self.result.truncated = true;
                return;
            }
            self.expanded.push(name.to_string());
            self.stack.push(name.to_string());
            let target = target.to_string();
            let name = name.to_string();
            self.walk(&target, depth + 1);
            self.stack.retain(|s| *s != name);
        }
    }
}

/// `npm run x` / `yarn x` 참조를 펼쳐서, 훅이 별칭 뒤에 숨지 못하게 해요.
/// 스크립트 이름마다 한 번만 펼치고(순환과 반복 참조도 끊겨요) 명령 수와 바이트에 한도를 둬요.
pub fn expand_script_detailed(command: &str, scripts: &[(String, String)], own: Option<&str>) -> Expansion {
    let mut ex = Expander {
        scripts,
        result: Expansion::default(),
        expanded: Vec::new(),
        stack: own.map(|s| vec![s.to_string()]).unwrap_or_default(),
        bytes: 0,
    };
    ex.walk(command, 0);
    ex.result
}

pub fn expand_script(command: &str, scripts: &[(String, String)], own: Option<&str>) -> Vec<String> {
    expand_script_detailed(command, scripts, own).parts
}

#[derive(Debug, PartialEq, Eq)]
pub enum HookLevel {
    Benign,
    Unknown,
    Dangerous(&'static str),
}

pub fn classify_hook(command: &str, scripts: &[(String, String)], own: Option<&str>) -> HookLevel {
    let Expansion { parts, cyclic, truncated } = expand_script_detailed(command, scripts, own);
    let whole = parts.join(" && ");
    if let Some(danger) =
        first_match(&DANGEROUS_HOOK_PATTERNS, &whole).or_else(|| first_match(&PIPE_TO_SHELL_VARIANTS, &whole))
    {
        return HookLevel::Dangerous(danger.label.unwrap_or("match"));
    }
    // 덜 펼쳐졌거나 자기 자신을 가리키는 훅은 "평범하다"고 보증할 수 없어요.
    if !cyclic && !truncated && parts.iter().all(|p| BENIGN_HOOK_COMMANDS.iter().any(|s| test(&s.re, p))) {
        return HookLevel::Benign;
    }
    HookLevel::Unknown
}

struct Hook<'a> {
    hook: &'static str,
    command: &'a str,
    scripts: &'a [(String, String)],
    line: Option<u32>,
}

fn each_hook(file: &ScanFile) -> Vec<Hook<'_>> {
    let Some(pkg) = parse_package_json(file) else { return Vec::new() };
    INSTALL_HOOKS
        .iter()
        .copied()
        .filter_map(|hook| {
            script(&pkg.scripts, hook).map(|command| Hook {
                hook,
                command,
                scripts: &pkg.scripts,
                line: line_of_key(file, hook),
            })
        })
        .collect()
}

fn check_lifecycle_hooks(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for Hook { hook, command, scripts, line } in each_hook(file) {
        let level = classify_hook(command, scripts, Some(hook));
        if matches!(level, HookLevel::Dangerous(_)) {
            continue; // SC-002가 보고해요.
        }
        let benign = level == HookLevel::Benign;
        // "prepare"는 배포된 tarball을 설치할 때는 돌지 않고, git·로컬 설치 때만 돌아요.
        let severity = if benign {
            Severity::Info
        } else if hook == "prepare" {
            Severity::Low
        } else {
            Severity::Medium
        };
        let detail = if benign {
            format!("\"{hook}\" only runs a routine build command.")
        } else if hook == "prepare" {
            "\"prepare\" runs automatically when the package is installed from git or a local directory."
                .to_string()
        } else {
            format!("\"{hook}\" runs automatically during npm install.")
        };
        out.push(Match {
            line,
            snippet: Some(snip(&format!("\"{hook}\": \"{command}\""))),
            severity: Some(severity),
            detail: Some(detail),
            ..Match::default()
        });
    }
    out
}

fn check_dangerous_hooks(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for Hook { hook, command, scripts, line } in each_hook(file) {
        let HookLevel::Dangerous(why) = classify_hook(command, scripts, Some(hook)) else { continue };
        let expanded = expand_script(command, scripts, Some(hook)).join(" && ");
        out.push(Match {
            line,
            snippet: Some(snip(&format!("\"{hook}\": \"{expanded}\""))),
            detail: Some(format!("\"{hook}\" contains {why}.")),
            ..Match::default()
        });
    }
    out
}

fn check_expansion_limit(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for Hook { hook, command, scripts, line } in each_hook(file) {
        let Expansion { parts, cyclic, truncated } = expand_script_detailed(command, scripts, Some(hook));
        if !cyclic && !truncated {
            continue;
        }
        let mut why: Vec<String> = Vec::new();
        if cyclic {
            why.push("a script refers back to itself".to_string());
        }
        if truncated {
            why.push(format!(
                "expansion stopped at the limit ({} commands / {} KB / depth {}) after {} command(s)",
                MAX_COMMANDS,
                MAX_BYTES >> 10,
                MAX_DEPTH,
                parts.len()
            ));
        }
        out.push(Match {
            line,
            snippet: Some(snip(&format!("\"{hook}\": \"{command}\""))),
            detail: Some(format!("\"{hook}\": {}.", why.join("; "))),
            ..Match::default()
        });
    }
    out
}

static SCRIPT_REF: Lazy = LazyLock::new(|| {
    rx(
        r"(?:^|[\s;&|])(?:(?:node|python\d?|bash|sh|zsh|ts-node|tsx|bun|deno run|ruby|perl)\s+(?:-[\w-]+(?:=\S+)?\s+)*)?((?:\.{1,2}\/)?[\w@./-]+\.(?:c?js|mjs|ts|py|sh|bash|rb|pl))\b",
        "",
    )
});
static EXEC_IN_SCRIPT: Lazy = LazyLock::new(|| {
    rx(
        r"\bchild_process\b|\b(exec|execSync|execFile|spawn|spawnSync)\s*\(|\bsubprocess\b|\bos\.(system|popen)\b|(?<![.\w])eval\s*\(|\bnew Function\b|\bchmod\b",
        "",
    )
});

fn posix_dirname(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) => "/",
        Some(i) => &path[..i],
        None => ".",
    }
}

/// `path.posix.normalize(path.posix.join(dir, rel))` (상대 경로만 다뤄요).
fn posix_join_normalize(dir: &str, rel: &str) -> String {
    let joined = if dir.is_empty() { rel.to_string() } else { format!("{dir}/{rel}") };
    let absolute = joined.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    let body = parts.join("/");
    match (absolute, body.is_empty()) {
        (true, _) => format!("/{body}"),
        (false, true) => ".".to_string(),
        (false, false) => body,
    }
}

fn check_hook_scripts(ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for file in ctx.files {
        for Hook { hook, command, scripts, line } in each_hook(file) {
            let expanded = expand_script(command, scripts, Some(hook)).join(" && ");
            let dir = posix_dirname(&file.path);
            let mut seen: Vec<String> = Vec::new();
            for m in SCRIPT_REF.find_iter(&expanded) {
                let Some(r) = m.group(1) else { continue };
                let rel = posix_join_normalize(if dir == "." { "" } else { dir }, &expanded[r]);
                let Some(script) = ctx.files.iter().find(|f| f.path == rel) else { continue };
                if seen.contains(&rel) || !script.is_text() {
                    continue;
                }
                seen.push(rel.clone());
                let network = first_match(&NETWORK_CALLS, &script.content);
                let dest = first_match(&EGRESS_DESTINATIONS, &script.content);
                let creds = first_match(&SENSITIVE_SOURCES, &script.content);
                let pipe = pipe_to_shell(&script.content)
                    .or_else(|| first_match(&REVERSE_SHELL, &script.content));
                let exec = test(&EXEC_IN_SCRIPT, &script.content);
                if network.is_none() && dest.is_none() && creds.is_none() && pipe.is_none() && !exec {
                    continue;
                }
                let mut traits: Vec<String> = Vec::new();
                if let Some(s) = network {
                    traits.push(format!("network access ({})", s.label.unwrap_or("")));
                }
                if let Some(s) = dest {
                    traits.push(format!("suspicious destination ({})", s.label.unwrap_or("")));
                }
                if let Some(s) = creds {
                    traits.push(format!("credential access ({})", s.label.unwrap_or("")));
                }
                if let Some(s) = pipe {
                    traits.push(format!("download-and-execute ({})", s.label.unwrap_or("")));
                }
                if exec {
                    traits.push("process execution".to_string());
                }
                let severity = if dest.is_some() || creds.is_some() || pipe.is_some() {
                    Severity::Critical
                } else {
                    Severity::High
                };
                out.push(Match {
                    file: Some(file.path.clone()),
                    line,
                    severity: Some(severity),
                    snippet: Some(snip(&format!("\"{hook}\": \"{command}\" → {rel}"))),
                    detail: Some(format!(
                        "Install hook \"{hook}\" runs {rel}, which performs: {}.",
                        traits.join(", ")
                    )),
                    ..Match::default()
                });
            }
        }
    }
    out
}

// ---------- Python ----------

static KNOWN_BUILD_BACKENDS: Lazy = LazyLock::new(|| {
    rx(
        r"^(setuptools\.build_meta(:__legacy__)?|hatchling\.build|flit_core\.buildapi|flit\.buildapi|poetry\.core\.masonry\.api|poetry_dynamic_versioning\.backend|pdm\.backend|pdm\.pep517\.api|maturin|scikit_build_core\.build|mesonpy|uv_build|whey|sipbuild\.api|setuptools_scm\.build_meta|jupyter_packaging\.build_api|hatch_jupyter_builder\.build)$",
        "",
    )
});
static BUILD_SYSTEM: Lazy = LazyLock::new(|| rx(r"^\[build-system\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))", "m"));
static BACKEND_PATH: Lazy = LazyLock::new(|| rx(&format!(r"{LINE_LEAD}backend-path\s*=\s*(.+)$"), "m"));
static BUILD_BACKEND: Lazy =
    LazyLock::new(|| rx(&format!(r#"{LINE_LEAD}build-backend\s*=\s*["']([^"']+)["']"#), "m"));

fn check_pyproject_backend(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    if file.base != "pyproject.toml" {
        return out;
    }
    let content = &file.content;
    let Some(section) = BUILD_SYSTEM.find(content) else { return out };
    let offset = section.start();
    let whole = &content[section.range()];
    let body = section.group(1).map(|r| &content[r]).unwrap_or("");
    let backend_path = BACKEND_PATH.find(body).map(|m| &body[m.range()]);
    if let Some(found) = backend_path {
        out.push(Match {
            line: Some(line_of(content, offset + whole.find(found).unwrap_or(0))),
            snippet: Some(snip(found)),
            detail: Some(
                "An in-tree build backend (backend-path) runs arbitrary project code during pip install / build."
                    .to_string(),
            ),
            ..Match::default()
        });
    }
    if let Some(m) = BUILD_BACKEND.find(body) {
        let found = &body[m.range()];
        let name = m.group(1).map(|r| &body[r]).unwrap_or("");
        if !test(&KNOWN_BUILD_BACKENDS, name) && backend_path.is_none() {
            out.push(Match {
                line: Some(line_of(content, offset + whole.find(found).unwrap_or(0))),
                snippet: Some(snip(found)),
                severity: Some(Severity::Low),
                detail: Some(format!("Build backend \"{name}\" is not one of the well-known backends.")),
                ..Match::default()
            });
        }
    }
    out
}

// ---------- CI · 빌드 파일 ----------

static PR_TARGET: Lazy = LazyLock::new(|| rx(r"\bpull_request_target\b", ""));
static PR_CHECKOUT: Lazy = LazyLock::new(|| {
    rx(r"ref:\s*\$\{\{\s*github\.event\.pull_request\.head\.(sha|ref)|refs\/pull\/\$\{\{", "")
});

fn check_workflow(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    if test(&PR_TARGET, &file.content) {
        if let Some(m) = PR_CHECKOUT.find(&file.content) {
            out.push(Match {
                line: Some(line_of(&file.content, m.start())),
                snippet: Some(snip(&file.content[m.range()])),
                detail: Some(
                    "pull_request_target checks out untrusted PR code while holding repository secrets."
                        .to_string(),
                ),
                ..Match::default()
            });
        }
    }
    out
}

// ---------- 의존성 ----------

struct Dep {
    ecosystem: Registry,
    name: String,
    spec: String,
    line: Option<u32>,
}

fn npm_deps(file: &ScanFile) -> Vec<Dep> {
    let Some(pkg) = parse_package_json(file) else { return Vec::new() };
    // 의존성마다 파일을 다시 훑지 않게, 따옴표로 묶인 글이 처음 나온 줄을 한 번에 모아 둬요.
    let mut first_line: HashMap<&str, u32> = HashMap::new();
    for (i, line) in file.lines().enumerate() {
        let mut parts = line.split('"');
        // 맨 앞과 맨 뒤 토막은 따옴표 사이가 아니에요.
        let _ = (parts.next(), parts.next_back());
        for part in parts {
            first_line.entry(part).or_insert(i as u32 + 1);
        }
    }
    let line_of_key = |key: &str| first_line.get(key).copied();
    let mut out = Vec::new();
    if let Some(name) = &pkg.name {
        out.push(Dep {
            ecosystem: Registry::Npm,
            name: name.clone(),
            spec: String::new(),
            line: line_of_key("name"),
        });
    }
    for (name, spec) in &pkg.deps {
        out.push(Dep {
            ecosystem: Registry::Npm,
            name: name.clone(),
            spec: spec.clone(),
            line: line_of_key(name),
        });
    }
    out
}

static PY_REQ: Lazy = LazyLock::new(|| {
    rx(r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)\s*(\[[^\]]*\])?\s*((?:[=<>!~]=?|@)\s*[^;#]*)?", "")
});
static REQ_SKIP: Lazy = LazyLock::new(|| rx(r"^\s*(#|-|$)", ""));
static REQ_URL: Lazy = LazyLock::new(|| rx(r"^\s*(https?|git\+)", ""));
static QUOTED: Lazy = LazyLock::new(|| rx(r#"["']([^"'\n]+)["']"#, ""));
static URL_REQ: Lazy = LazyLock::new(|| rx(r"^(git\+|https?:)", ""));
/// PEP 621 / PEP 518 배열: `dependencies = [...]`, `requires = [...]`.
static DEP_ARRAYS: Lazy =
    LazyLock::new(|| rx(&format!(r"{LINE_LEAD}(?:dependencies|requires)\s*=\s*\[([^\]]*)\]"), "m"));
/// optional-dependencies / dependency-groups 표 안의 모든 배열. 본문은 줄 맨 앞의 `[` 앞까지예요.
/// `[\s\S]*?`로 적으면 엔진이 표마다 파일 끝까지 먼저 훑어서, 짧은 표가 수만 개일 때 제곱으로 느려져요.
static DEP_TABLES: Lazy = LazyLock::new(|| {
    rx(r"^\[(?:project\.optional-dependencies|dependency-groups)\]\s*$([^\[]*(?:(?<!^)\[[^\[]*)*)", "m")
});
static POETRY_TABLES: Lazy = LazyLock::new(|| {
    rx(r"^\[tool\.poetry(?:\.group\.[\w-]+)?\.dependencies\]\s*$([^\[]*(?:(?<!^)\[[^\[]*)*)", "m")
});
static POETRY_KV: Lazy = LazyLock::new(|| rx(r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)\s*=\s*(.+)$", ""));

fn py_req(text: &str) -> Option<(String, String)> {
    let m = PY_REQ.find(text)?;
    let name = m.group(1).map(|r| text[r].to_string())?;
    let spec = m.group(3).map(|r| js_trim(&text[r]).to_string()).unwrap_or_default();
    Some((name, spec))
}

fn pypi_deps(file: &ScanFile) -> Vec<Dep> {
    let mut out = Vec::new();
    let content = &file.content;
    if test(&REQUIREMENTS, &file.base) {
        for (i, line) in file.lines().enumerate() {
            if test(&REQ_SKIP, line) || test(&REQ_URL, line) {
                continue;
            }
            if let Some((name, spec)) = py_req(line) {
                out.push(Dep { ecosystem: Registry::Pypi, name, spec, line: Some(i as u32 + 1) });
            }
        }
    } else if file.base == "pyproject.toml" {
        let mut add_strings = |block: &str, block_offset: usize| {
            for sm in QUOTED.find_iter(block) {
                let inner = sm.group(1).map(|r| &block[r]).unwrap_or("");
                if test(&URL_REQ, inner) {
                    continue;
                }
                if let Some((name, spec)) = py_req(inner) {
                    out.push(Dep {
                        ecosystem: Registry::Pypi,
                        name,
                        spec,
                        line: Some(file.line_at(block_offset + sm.start())),
                    });
                }
            }
        };
        for (re, text) in [(&DEP_ARRAYS, up_to_last(content, "]", 0)), (&DEP_TABLES, content.as_str())] {
            for m in re.find_iter(text) {
                if let Some(r) = m.group(1) {
                    add_strings(&content[r.clone()], r.start);
                }
            }
        }
        for m in POETRY_TABLES.find_iter(content) {
            let start = file.line_at(m.start());
            let body = m.group(1).map(|r| &content[r]).unwrap_or("");
            for (i, line) in body.split('\n').enumerate() {
                let Some(kv) = POETRY_KV.find(line) else { continue };
                let name = kv.group(1).map(|r| &line[r]).unwrap_or("");
                if name != "python" {
                    out.push(Dep {
                        ecosystem: Registry::Pypi,
                        name: name.to_string(),
                        spec: kv.group(2).map(|r| line[r].to_string()).unwrap_or_default(),
                        line: Some(start + i as u32),
                    });
                }
            }
        }
    }
    out
}

/// PyPI 이름 정규화: 소문자, `.` `_` 묶음은 `-`.
fn normalize_py(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut in_sep = false;
    for c in name.to_lowercase().chars() {
        if c == '.' || c == '_' {
            if !in_sep {
                out.push('-');
            }
            in_sep = true;
        } else {
            out.push(c);
            in_sep = false;
        }
    }
    out
}

static PYPI_NORMALIZED: LazyLock<Vec<String>> =
    LazyLock::new(|| POPULAR_PYPI.iter().map(|n| normalize_py(n)).collect());

fn without_separators(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '-' | '_' | '.')).collect()
}

/// 이름이 흉내 내는 인기 패키지가 있으면 (대상, 편집 거리).
pub fn typosquat_of(name: &str, ecosystem: Registry) -> Option<(String, usize)> {
    if ecosystem == Registry::Npm && name.starts_with('@') {
        let scope = name.split('/').next().unwrap_or("").to_lowercase();
        if POPULAR_NPM_SCOPES.contains(&scope.as_str()) {
            return None;
        }
        for popular in POPULAR_NPM_SCOPES {
            let d = edit_distance(&scope, popular, 2);
            if d >= 1 && d <= if popular.len() >= 12 { 2 } else { 1 } {
                return Some((format!("{popular}/…"), d));
            }
        }
        return None;
    }
    let npm = ecosystem == Registry::Npm;
    let candidate = if npm { name.to_lowercase() } else { normalize_py(name) };
    let popular_list: Vec<&str> =
        if npm { POPULAR_NPM.to_vec() } else { PYPI_NORMALIZED.iter().map(String::as_str).collect() };
    let legit = if npm { KNOWN_LEGIT_NPM } else { KNOWN_LEGIT_PYPI };
    if utf16_len(&candidate) < 4 || popular_list.contains(&candidate.as_str()) || legit.contains(&candidate.as_str())
    {
        return None;
    }
    // "<이름>2" / "<이름>3" 후속작(mysql2, httpx2, boto3)은 자리 잡은 정상적인 이름 짓기예요.
    if candidate.ends_with(|c: char| c.is_ascii_digit()) && popular_list.contains(&&candidate[..candidate.len() - 1])
    {
        return None;
    }
    let bare = without_separators(&candidate);
    for popular in popular_list {
        if popular.len() < 5 {
            continue;
        }
        let limit = if popular.len() >= 10 { 2 } else { 1 };
        let d = edit_distance(&candidate, popular, limit);
        if d >= 1 && d <= limit {
            return Some((popular.to_string(), d));
        }
        // 구분자 장난: "cross-env"를 "crossenv" / "cross_env" / "cross.env"로.
        if bare == without_separators(popular) {
            return Some((popular.to_string(), 1));
        }
    }
    None
}

fn check_typosquat(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let deps = if file.base == "package.json" { npm_deps(file) } else { pypi_deps(file) };
    let mut out = Vec::new();
    for dep in deps {
        if let Some((target, distance)) = typosquat_of(&dep.name, dep.ecosystem) {
            let shown = if dep.ecosystem == Registry::Pypi {
                format!("{}{}", dep.name, dep.spec)
            } else if dep.spec.is_empty() {
                dep.name.clone()
            } else {
                format!("{}@{}", dep.name, dep.spec)
            };
            out.push(Match {
                line: dep.line,
                snippet: Some(snip(&shown)),
                detail: Some(format!(
                    "\"{}\" is {} edit(s) away from the popular {} package \"{}\".",
                    dep.name,
                    distance,
                    dep.ecosystem.as_str(),
                    target
                )),
                ..Match::default()
            });
        }
    }
    out
}

fn check_registry_typosquat(ctx: &ScanContext) -> Vec<Match> {
    let Some(reg) = ctx.registry else { return Vec::new() };
    let Some((target, distance)) = typosquat_of(&reg.name, reg.registry) else { return Vec::new() };
    // 내려받은 tarball의 매니페스트가 같은 이름을 이미 보고했으면 겹치지 않게 해요.
    let reported = ctx
        .files
        .iter()
        .any(|f| f.base == "package.json" && npm_deps(f).first().is_some_and(|d| d.name == reg.name));
    if reported {
        return Vec::new();
    }
    vec![Match {
        snippet: Some(reg.name.clone()),
        detail: Some(format!(
            "\"{}\" is {} edit(s) away from the popular {} package \"{}\".",
            reg.name,
            distance,
            reg.registry.as_str(),
            target
        )),
        ..Match::default()
    }]
}

static NON_REGISTRY_SPEC: Lazy = LazyLock::new(|| {
    rx(r"^(git(\+\w+)?:|git@|https?:|github:|gitlab:|bitbucket:|[\w.-]+\/[\w.-]+(#.*)?$)", "")
});
static HASH_COMMENT: Lazy = LazyLock::new(|| rx(r"^\s*#", ""));
static INDEX_OPTION: Lazy =
    LazyLock::new(|| rx(r"^\s*(-i|--index-url|--extra-index-url|--find-links|-f)\s+\S+", ""));
static PYPI_HOST: Lazy = LazyLock::new(|| rx(r"pypi\.org|files\.pythonhosted\.org", ""));
static URL_DEP: Lazy = LazyLock::new(|| rx(r#"(^|\s|["'])(git\+(https?|ssh)|https?):\/\/\S+"#, ""));
static AT_URL: Lazy = LazyLock::new(|| rx(r"@\s*(git\+|https?:)", ""));

fn check_dependency_sources(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    if file.base == "package.json" {
        for dep in npm_deps(file) {
            if !dep.spec.is_empty() && test(&NON_REGISTRY_SPEC, &dep.spec) {
                out.push(Match {
                    line: dep.line,
                    snippet: Some(snip(&format!("\"{}\": \"{}\"", dep.name, dep.spec))),
                    detail: Some("Dependency is fetched from a URL / git repository instead of the registry, bypassing registry scanning and immutability.".to_string()),
                    ..Match::default()
                });
            }
        }
        return out;
    }
    let requirements = file.base.starts_with("requirements");
    for (i, line) in file.lines().enumerate() {
        if test(&HASH_COMMENT, line) {
            continue;
        }
        let detail = if test(&INDEX_OPTION, line) && !test(&PYPI_HOST, line) {
            "A custom package index can shadow public package names (dependency confusion)."
        } else if test(&URL_DEP, line) && (requirements || test(&AT_URL, line)) {
            "Dependency is installed straight from a URL / git repository."
        } else {
            continue;
        };
        out.push(Match {
            line: Some(i as u32 + 1),
            snippet: Some(snip(line)),
            detail: Some(detail.to_string()),
            ..Match::default()
        });
    }
    out
}

static PTH_IMPORT: Lazy = LazyLock::new(|| rx(r"^\s*import\s", ""));

fn check_pth(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        if test(&PTH_IMPORT, line) {
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snip(line)),
                detail: Some(
                    "Lines starting with \"import\" in a .pth file are executed on every Python interpreter start."
                        .to_string(),
                ),
                ..Match::default()
            });
        }
    }
    out
}

fn pipe_to_shell(text: &str) -> Option<&'static Spec> {
    first_match(&PIPE_TO_SHELL, text).or_else(|| first_match(&PIPE_TO_SHELL_VARIANTS, text))
}

/// 이어 쓴 명령(줄 끝의 `\`, PowerShell의 `` ` ``, `|`, `&&`)을 모은 한 줄.
struct Command<'a> {
    /// 첫 줄 (0부터).
    first: usize,
    /// 모은 줄 수.
    count: usize,
    text: Cow<'a, str>,
}

/// YAML의 `run: |`. 파이프가 아니라 여러 줄 글의 시작이에요.
static BLOCK_SCALAR: Lazy = LazyLock::new(|| rx(r":\s*\|\s*$", ""));

/// 다음 줄로 이어지면 그 앞까지의 글.
fn continued(line: &str) -> Option<&str> {
    let t = line.trim_end();
    if let Some(rest) = t.strip_suffix('\\') {
        return Some(rest);
    }
    if t.ends_with(" `") {
        return t.strip_suffix('`');
    }
    // `|`로 시작해서 `|`로 끝나는 줄은 마크다운 표예요.
    let pipe = t.ends_with('|') && !t.trim_start().starts_with('|') && !test(&BLOCK_SCALAR, t);
    (pipe || t.ends_with("&&")).then_some(t)
}

fn command_lines(file: &ScanFile) -> Vec<Command<'_>> {
    const MAX_JOINED: usize = 20;
    let mut out = Vec::new();
    let mut i = 0;
    while i < file.line_count() {
        let first = i;
        let mut text = Cow::Borrowed(file.line(i));
        while i + 1 < file.line_count() && i - first < MAX_JOINED {
            let Some(rest) = continued(file.line(i)) else { break };
            let keep = text.len() - file.line(i).len() + rest.len();
            let joined = text.to_mut();
            joined.truncate(keep);
            joined.push(' ');
            joined.push_str(file.line(i + 1));
            i += 1;
        }
        out.push(Command { first, count: i - first + 1, text });
        i += 1;
    }
    out
}

// ---------- 내려받아 저장한 뒤 실행 ----------

/// 저장할 이름을 정해서 내려받는 명령: `curl -o x`, `iwr … -OutFile x`, `curl … > x`.
static SAVE_AS: Lazy = LazyLock::new(|| {
    rx(
        r#"\b(?:curl|wget|iwr|irm|Invoke-WebRequest|Invoke-RestMethod|Start-BitsTransfer)(?:\.exe)?\s(?:[^\n|;&]|&(?![&\s])){0,400}?(?:(?<=\s)(?:-[a-z]*o|--output(?:-document)?|-OutFile|-Destination)(?:\s+|=)|(?<=\s)>\s*)["']?([^\s"'|;&`)<>]+)"#,
        "i",
    )
});
/// URL의 파일 이름 그대로 저장하는 명령: `wget URL`, `curl -LO URL`.
static SAVE_BY_URL: Lazy = LazyLock::new(|| {
    rx(
        r#"\b(?:wget|curl(?=[^\n|;]{0,400}\s(?:-[a-zA-Z]*O[a-zA-Z]*|--remote-name(?:-all)?)\b))(?:\.exe)?\s(?:[^\n|;&]|&(?![&\s])){0,400}?https?:\/\/[^\s"'|;&`)<>?#]*\/([^\s"'|;&`)<>\/?#]+)"#,
        "",
    )
});
/// 그 밖의 저장: `DownloadFile(url, 'x')`, `certutil … url x`, `curl … | tee x`.
static SAVE_OTHERWISE: Lazy = LazyLock::new(|| {
    rx(
        r#"\bDownloadFile\s*\([^,\n]{1,300},\s*["']?([^\s"'`)]+)|\bcertutil(?:\.exe)?\s[^\n|;&]{0,200}https?:\/\/\S+\s+["']?([^\s"'|;&`]+)|\b(?:curl|wget)\s(?:[^\n|;&]|&(?![&\s])){0,300}\|\s*(?:sudo\s+)?tee\s+(?:-a\s+)?["']?([^\s"'|;&`]+)"#,
        "i",
    )
});
/// 변수에 담기: `$s = irm URL`, `S=$(curl URL)`.
static SAVE_IN_VARIABLE: Lazy = LazyLock::new(|| {
    rx(
        r#"(?:^|[\s;&|({`])\$?(\w+)\s*=\s*["']?(?:\$?\(\s*)?(?:curl|wget|iwr|irm|Invoke-WebRequest|Invoke-RestMethod)\s"#,
        "i",
    )
});
/// 셸·인터프리터에 파일을 넘겨 실행: `bash x`, `powershell -File x`, `Start-Process x`.
/// 영어 낱말이기도 한 `start`·`source`가 있어서 명령 자리에 있을 때만 봐요.
static RUN_WITH: Lazy = LazyLock::new(|| {
    rx(
        r#"(?:^\s*(?:(?:[-*+]|\d+[.)])\s+)?(?:(?:[$>#%]|PS[^>\n]{0,60}>)\s*)?|[;&|(`{"']\s*|\b(?:sudo|then|do|exec|nohup|time|env|run|execute|and|with|via|using)\s+(?:-\w+\s+(?:\w+\s+)??){0,4}|\b[A-Za-z_]\w*=[^\s;|&]{0,200}\s+)(?:&\s*)?(?:[^\s"'`;&|()]{0,120}[\\\/])?((?:ba|z|da|k|fi)?sh|source|\.|python[\d.]*|node|perl|ruby|php|pwsh|powershell|cmd|start|Start-Process|msiexec|call)(?:\.exe)?\s+(?:(?:-{1,2}[\w-]+(?:\s+(?:Bypass|Unrestricted|RemoteSigned|Hidden|RunAs|Normal))?|\/[a-z]+)\s+){0,8}["']?([^\s"'`;&|()<>]+)"#,
        "i",
    )
});
/// 명령 자리에 온 경로: `./x`, `& .\x.ps1`, `sudo /tmp/x`. 글 속의 `` `/tmp/x` ``는 이야기만 하는 거예요.
static RUN_PATH: Lazy = LazyLock::new(|| {
    rx(
        r#"(?:^\s*(?:[$>#%]\s+)?|[;&|{]\s*|\b(?:sudo|then|do|exec|nohup|time)\s+|\b(?:runs?|execute|launch)\b[^`\n]{0,20}`|\bthen\s+`)(?:&\s*)?["']?((?:\.{1,2}|~|\$[\w:{}]+|[A-Za-z]:)?[\\\/][^\s"'`;&|()<>]+)|`((?:\.{1,2}|~)?[\\\/][^\s"'`;&|()<>]+)(?=\s+[^`\s])"#,
        "",
    )
});
/// 명령 자리에 온 윈도우 실행 파일: `setup.exe /S`.
static RUN_BARE: Lazy = LazyLock::new(|| {
    rx(r"(?:^\s*(?:[$>]\s+)?|[;&|`]\s*)([\w.-]+\.(?:exe|bat|cmd|msi|ps1))(?=\s+[-\/]|\s*$|\s*[;&|])", "i")
});
/// 파일 내용을 셸로: `cat x | bash`.
static RUN_BY_CAT: Lazy = LazyLock::new(|| {
    rx(r#"\bcat\s+["']?([^\s"'|;&`]+)["']?\s*\|\s*(?:sudo\s+)?(?:\/bin\/)?(?:ba|z|da)?sh\b"#, "")
});
/// 변수에 담은 글 실행: `iex $s`, `eval "$S"`.
static RUN_VARIABLE: Lazy =
    LazyLock::new(|| rx(r#"\b(?:eval|iex|Invoke-Expression|(?:ba|z|da)?sh\s+-c)[\s"'(]+\$\{?(\w+)"#, "i"));
/// 무엇이든 코드로 읽는 실행기. 나머지(`start`, `source`, `node` …)는 이름이 실행 파일다울 때만 봐요 —
/// `start result.mp4`는 재생이에요.
static RUNS_ANYTHING: Lazy =
    LazyLock::new(|| rx(r"^(?:(?:ba|z|da|k|fi)?sh|python[\d.]*|pwsh|powershell|cmd|msiexec)$", "i"));
/// `$file = Join-Path $env:TEMP 'result.png'`.
static VARIABLE_FILE: Lazy = LazyLock::new(|| rx(r#"\$(\w+)\s*=[^\n]{0,300}?[\w-](\.\w{1,8})["')\s]*$"#, ""));

const RUNNABLE_EXT: &[&str] = &[
    ".sh", ".bash", ".zsh", ".ps1", ".bat", ".cmd", ".exe", ".msi", ".py", ".pl", ".rb", ".run", ".appimage",
    ".command", ".vbs",
];
const SCRIPT_EXT: &[&str] = &[".js", ".mjs", ".cjs", ".ts", ".php"];

fn file_name(token: &str) -> Option<String> {
    let path = token.split(['?', '#']).next().unwrap_or("");
    let name = path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    (!name.is_empty() && !name.starts_with('-') && name != "null").then_some(name)
}

/// 확장자가 없거나 실행 파일의 확장자인지.
fn looks_runnable(name: &str, extra: &[&str]) -> bool {
    !name.contains('.') || RUNNABLE_EXT.iter().chain(extra).any(|e| name.ends_with(e))
}

fn first_group(m: &regress::Match) -> Option<std::ops::Range<usize>> {
    m.groups().skip(1).flatten().next()
}

/// 내려받아 저장한 파일을 뒤에서 그대로 실행하는 명령과 그 파일 이름. 두 이름이 같을 때만 봐요.
/// 이름을 묶지 않으면 "curl은 쓰지 말고 scripts/x.py를 실행"처럼 관계없는 두 명령이 이어져요.
fn runs_downloaded_file<'a>(lines: &'a [Command<'a>]) -> Vec<(&'a Command<'a>, String)> {
    const MAX_NAMES: usize = 64;
    let mut out = Vec::new();
    let mut saved: Vec<String> = Vec::new();
    // 데이터 파일 이름을 담은 변수 (`$file = … 'result.png'`).
    let mut data_vars: Vec<String> = Vec::new();
    for c in lines {
        let text: &str = &c.text;
        if let Some(m) = VARIABLE_FILE.find(text) {
            let (name, ext) = (m.group(1).map(|r| &text[r]), m.group(2).map(|r| &text[r]));
            if let (Some(name), Some(ext)) = (name, ext) {
                if data_vars.len() < MAX_NAMES && !looks_runnable(&ext.to_lowercase(), SCRIPT_EXT) {
                    data_vars.push(format!("${}", name.to_lowercase()));
                }
            }
        }
        // 같은 줄에서는 저장이 먼저 와야 해요.
        let mut here: Vec<(usize, String)> = Vec::new();
        for re in [&SAVE_AS, &SAVE_BY_URL, &SAVE_OTHERWISE] {
            if test(re, text) {
                here.extend(re.find_iter(text).filter_map(|m| Some((m.end(), file_name(&text[first_group(&m)?])?))));
            }
        }
        if let Some(m) = SAVE_IN_VARIABLE.find(text) {
            here.extend(m.group(1).map(|r| (m.end(), format!("${}", text[r].to_lowercase()))));
        }
        if saved.is_empty() && here.is_empty() {
            continue;
        }
        let known = |name: &str, at: usize| {
            saved.iter().any(|s| s == name) || here.iter().any(|(end, s)| *end <= at && s == name)
        };
        let mut hit: Option<String> = None;
        for m in RUN_WITH.find_iter(text) {
            let (Some(with), Some(r)) = (m.group(1), m.group(2)) else { continue };
            let Some(name) = file_name(&text[r.clone()]) else { continue };
            let opens_data = !test(&RUNS_ANYTHING, &text[with])
                && (!looks_runnable(&name, SCRIPT_EXT) || data_vars.contains(&name));
            if !opens_data && known(&name, r.start) {
                hit.get_or_insert(name);
            }
        }
        for re in [&RUN_PATH, &RUN_BARE, &RUN_BY_CAT] {
            for r in re.find_iter(text).filter_map(|m| first_group(&m)) {
                let Some(name) = file_name(&text[r.clone()]) else { continue };
                if looks_runnable(&name, &[]) && known(&name, r.start) {
                    hit.get_or_insert(name);
                }
            }
        }
        for r in RUN_VARIABLE.find_iter(text).filter_map(|m| m.group(1)) {
            let name = format!("${}", text[r.clone()].to_lowercase());
            if known(&name, r.start) {
                hit.get_or_insert(name);
            }
        }
        saved.extend(here.into_iter().map(|(_, name)| name));
        if let Some(name) = hit {
            // 같은 파일을 여러 번 실행해도 한 건이에요.
            saved.retain(|s| *s != name);
            out.push((c, name));
        }
        // 곧 실행할 파일은 방금 받은 것이니 오래된 이름부터 버려요.
        let extra = saved.len().saturating_sub(MAX_NAMES);
        saved.drain(..extra);
    }
    out
}

static URL: Lazy = LazyLock::new(|| rx(r#"https?:\/\/[^\s"'`|;)<>\\]+"#, "i"));

fn url_in(text: &str) -> Option<String> {
    URL.find(text).map(|m| text[m.range()].to_lowercase())
}

fn check_pipe_to_shell(file: &ScanFile, ctx: &ScanContext) -> Vec<Match> {
    // 평범한 문서에만 나오면 한 단계 낮춰요.
    let severity =
        if file.kind == FileKind::Markdown && !file.is_agent_doc { Severity::Medium } else { Severity::High };
    let report = |line: usize, text: &str, severity: Severity, what: &str| Match {
        line: Some(line as u32 + 1),
        snippet: Some(snip(text)),
        severity: Some(severity),
        detail: Some(format!("Matched: {what}.")),
        ..Match::default()
    };
    let lines = command_lines(file);
    let mut out: Vec<Match> = Vec::new();
    let mut urls: Vec<String> = Vec::new();
    let mut variants: Vec<(usize, &str, &'static Spec)> = Vec::new();
    for c in &lines {
        let mut alone = false;
        for i in c.first..c.first + c.count {
            let line = file.line(i);
            if let Some(hit) = first_match(&PIPE_TO_SHELL, line) {
                out.push(report(i, line, severity, hit.label.unwrap_or("match")));
                urls.extend(url_in(line));
                alone = true;
            } else if let Some(hit) = first_match(&PIPE_TO_SHELL_VARIANTS, line) {
                variants.push((i, line, hit));
                alone = true;
            }
        }
        if alone || c.count == 1 {
            continue;
        }
        // 이어 쓴 `curl … | python3 -m json.tool`은 흔한 API 예시예요. 옵션을 가려 보는 자체 패턴에 맡겨요.
        let joined =
            PIPE_TO_SHELL.iter().filter(|s| s.label != Some("curl | interpreter")).find(|s| test(&s.re, &c.text));
        if let Some(hit) = joined.or_else(|| first_match(&PIPE_TO_SHELL_VARIANTS, &c.text)) {
            variants.push((c.first, &c.text, hit));
        }
    }
    // 같은 설치 주소를 다르게 적은 것은 새 증거가 아니에요.
    for (i, text, hit) in variants {
        let url = url_in(text);
        if url.as_ref().is_some_and(|u| urls.contains(u)) {
            continue;
        }
        urls.extend(url);
        out.push(Match { extra: true, ..report(i, text, severity, hit.label.unwrap_or("match")) });
    }
    // chmod까지 하는 사슬은 SE-007이 보고해요. 같은 일을 두 번 세지 않아요.
    if !reports_chmod_chain(file, ctx) {
        for (c, name) in runs_downloaded_file(&lines) {
            // 공식 설치 파일을 받아 실행하는 안내(Miniconda, get-pip.py)가 흔해서 Medium(물어보기)이에요.
            // High로 두면 평범한 설치 안내가 다른 설치 줄과 더해져 BLOCK이 돼요.
            let what = format!("downloaded file is executed ({name})");
            out.push(Match { extra: true, ..report(c.first, &c.text, Severity::Medium, &what) });
        }
    }
    out.sort_by_key(|m| (m.severity.map(std::cmp::Reverse), m.line));
    out
}

fn package_json(f: &ScanFile) -> bool {
    f.base == "package.json"
}

fn setup_py(f: &ScanFile) -> bool {
    f.base == "setup.py"
}

fn pyproject(f: &ScanFile) -> bool {
    f.base == "pyproject.toml"
}

fn text(f: &ScanFile) -> bool {
    f.is_text()
}

fn workflow(f: &ScanFile) -> bool {
    f.kind == FileKind::Workflow
}

fn build_file(f: &ScanFile) -> bool {
    f.base == "build.rs"
        || f.base == "makefile"
        || f.base == "gnumakefile"
        || f.ext == ".mk"
        || f.base == "cmakelists.txt"
        || f.ext == ".cmake"
}

fn dependency_manifest(f: &ScanFile) -> bool {
    f.base == "package.json" || f.base == "pyproject.toml" || test(&REQUIREMENTS, &f.base)
}

fn pth(f: &ScanFile) -> bool {
    f.ext == ".pth" && f.is_text()
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule { applies: Some(package_json), check: Some(check_lifecycle_hooks), ..Rule::new("SC-001") },
        Rule { applies: Some(package_json), check: Some(check_dangerous_hooks), ..Rule::new("SC-002") },
        Rule { check_project: Some(check_hook_scripts), ..Rule::new("SC-003") },
        Rule { applies: Some(setup_py), patterns: Some(&SETUP_PY_CMDCLASS), ..Rule::new("SC-004") },
        Rule { applies: Some(setup_py), patterns: Some(&SETUP_PY_RISKY), ..Rule::new("SC-005") },
        Rule { applies: Some(pyproject), check: Some(check_pyproject_backend), ..Rule::new("SC-006") },
        Rule { applies: Some(text), check: Some(check_pipe_to_shell), ..Rule::new("SC-007") },
        Rule {
            applies: Some(workflow),
            patterns: Some(&WORKFLOW_PATTERNS),
            check: Some(check_workflow),
            ..Rule::new("SC-008")
        },
        Rule { applies: Some(build_file), patterns: Some(&BUILD_SCRIPT_PATTERNS), ..Rule::new("SC-009") },
        Rule {
            applies: Some(dependency_manifest),
            check: Some(check_typosquat),
            check_project: Some(check_registry_typosquat),
            ..Rule::new("SC-010")
        },
        Rule {
            applies: Some(dependency_manifest),
            check: Some(check_dependency_sources),
            ..Rule::new("SC-011")
        },
        Rule { applies: Some(package_json), check: Some(check_expansion_limit), ..Rule::new("SC-013") },
        Rule { applies: Some(pth), check: Some(check_pth), ..Rule::new("SC-012") },
        Rule { patterns: Some(&super::tables::SOURCE_REDIRECT), ..Rule::new("SC-014") },
    ]
});

pub fn engine() -> Engine {
    Engine { id: Category::SupplyChain, title: "Supply chain", rules: &RULES, skip: None, run: None }
}
