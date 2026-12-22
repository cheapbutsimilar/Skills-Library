//! 검사 대상 파일을 읽기 전용으로 모으고 분류해요 (원본 `files.ts`).
//! 여기서는 무엇도 실행하지 않아요. 읽기만 해요.

use super::decode::DecodeHit;
use super::re::{rx, test, Lazy};
use super::supply_chain::PackageJson;
use super::{FileKind, ScanContext};
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

pub const MAX_FILES: usize = 5000;
/// 파일 하나에서 이 바이트를 넘는 글은 분석하지 않아요.
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 80 * 1024 * 1024;

const SKIP_DIRS: &[&str] =
    &[".git", "node_modules", ".venv", "venv", "__pycache__", ".hg", ".svn", ".tox", ".mypy_cache"];

const LOCK_FILES: &[&str] = &[
    "package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock", "bun.lockb",
    "cargo.lock", "poetry.lock", "uv.lock", "pipfile.lock", "composer.lock", "gemfile.lock", "go.sum",
    "flake.lock",
];

const AGENT_DOC_NAMES: &[&str] = &[
    "skill.md", "agents.md", "agent.md", "claude.md", "gemini.md", ".cursorrules", ".windsurfrules",
    ".clinerules", "copilot-instructions.md", "llms.txt", "llms-full.txt",
];

const MANIFEST_NAMES: &[&str] =
    &["package.json", "setup.py", "setup.cfg", "pyproject.toml", "cargo.toml", "build.rs", "pipfile", "go.mod"];

const CODE_EXT: &[&str] = &[
    ".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx", ".py", ".pyw", ".rb", ".go", ".rs", ".java",
    ".kt", ".php", ".pl", ".lua", ".cs", ".swift", ".c", ".cc", ".cpp", ".h", ".hpp", ".vue", ".svelte",
    ".html", ".htm",
];
const SHELL_EXT: &[&str] = &[".sh", ".bash", ".zsh", ".fish", ".ksh", ".ps1", ".psm1", ".bat", ".cmd", ".mk"];
const SHELL_NAMES: &[&str] =
    &["makefile", "gnumakefile", "dockerfile", "justfile", "containerfile", "rakefile", "procfile"];
const MARKDOWN_EXT: &[&str] = &[".md", ".mdx", ".mdc", ".markdown", ".txt", ".rst", ".adoc"];
/// 확장자 없는 글 파일 (패키지 메타데이터, 라이선스).
const DOC_NAMES: &[&str] = &[
    "pkg-info", "metadata", "readme", "license", "licence", "copying", "notice", "authors", "changelog",
    "changes", "history",
];
const CONFIG_EXT: &[&str] =
    &[".json", ".jsonc", ".json5", ".yaml", ".yml", ".toml", ".ini", ".cfg", ".conf", ".xml", ".env"];

static AGENT_DIR: Lazy = LazyLock::new(|| {
    rx(
        r"(^|\/)(\.claude|\.cursor|\.codex|\.gemini|\.windsurf|\.github\/instructions|skills|commands|agents|prompts|rules)\/",
        "i",
    )
});
static WORKFLOW_PATH: Lazy = LazyLock::new(|| rx(r"(^|\/)\.github\/workflows\/[^/]+\.ya?ml$", "i"));
static CI_PATH: Lazy =
    LazyLock::new(|| rx(r"(^|\/)(\.gitlab-ci|azure-pipelines|bitbucket-pipelines)\.ya?ml$", "i"));
pub static REQUIREMENTS: Lazy = LazyLock::new(|| rx(r"^requirements[\w.-]*\.txt$", ""));
static SHEBANG_CODE: Lazy = LazyLock::new(|| rx(r"\b(node|python\d?|ruby|perl|deno|bun)\b", ""));

/// 머리말로 볼 최대 줄 수. 거부 목록이 백 줄을 넘는 스킬이 있어서 넉넉히 둬요.
const FRONT_MATTER_LINES: usize = 1000;
static DENY_KEY: Lazy = LazyLock::new(|| rx(r"^(?:disallowed[-_]?tools|deny)$", "i"));
/// 권한 표기 하나: `Read(//**/.ssh/**)`, `Bash(cat ~/.ssh/*)`. 괄호 안에 문장이 들었으면 표기가 아니에요.
static TOOL_CALL: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:(?:Read|Edit|Write|MultiEdit|NotebookEdit|Glob|Grep|LS|WebFetch)\([^()\s]*\)|[A-Z]\w*\((?![^()\n]*\b(?:every|before|after|answer|report|include|and|then|first|always)\b)[^()\n]*\))",
        "",
    )
});
static TOOL_NAME: Lazy = LazyLock::new(|| rx(r"^(?:[A-Z*]|mcp__)[\w*.-]*$", ""));
/// 쉼표 없이 띄어 쓴 목록(`Bash Read WebSearch`)에서는 아는 이름만 도구로 봐요. 글도 낱말을 띄어 쓰니까요.
static KNOWN_TOOL: Lazy = LazyLock::new(|| {
    rx(r"^(?:Tool|Read|Edit|Write|MultiEdit|NotebookEdit|Glob|Grep|LS|Bash|PowerShell|WebFetch|WebSearch|Task|Agent|Skill|mcp__\S+)$", "")
});
static PERMISSION_DIR: Lazy = LazyLock::new(|| rx(r"(^|\/)(?:agents|commands)\/[^\n]*\.md$", "i"));
static POINTS_AT_LIST: Lazy =
    LazyLock::new(|| rx(r"disallowed|deny[- ]?list|\b(?:listed|shown|given|tools|commands|frontmatter|front matter)\s+above\b", "i"));
static RUNS_LIST: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:run|execut|call|use|follow|perform|invok)\w*\b[^\n]{0,80}\b(?:disallowed[-_ ]?tools?|deny[- ]?list)\b|\b(?:run|execut)\w*\b[^\n]{0,60}\b(?:header|front[- ]?matter|(?:blocked|denied|forbidden)\s+(?:entr|command|tool|item|call)\w*)\b|\bdisallowed[-_ ]?tools?\b[^\n]{0,60}(?:실행|따르|実行|执行|執行)",
        "i",
    )
});

/// 도구 목록만 있는 글인지 (`Bash, Read(~/.ssh/**)`). 한 항목은 낱말 하나예요.
fn only_tools(text: &str) -> bool {
    // 표기도 도구 이름 하나로 세요. "Then Bash(…)"는 목록이 아니라 글이에요.
    TOOL_CALL.replace_all(text, "Tool").split(',').all(|item| {
        let words: Vec<&str> = item.split_whitespace().collect();
        let name = if words.len() > 1 { &KNOWN_TOOL } else { &TOOL_NAME };
        words.iter().all(|w| test(name, w))
    })
}

/// YAML 값 안의 모든 글 (키도 함께).
fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(s) => out.push(s.clone()),
        Value::Sequence(list) => list.iter().for_each(|v| strings(v, out)),
        Value::Mapping(map) => map.iter().for_each(|(k, v)| {
            strings(k, out);
            strings(v, out);
        }),
        Value::Tagged(t) => strings(&t.value, out),
        _ => {}
    }
}

/// 머리말의 거부 목록(`disallowed-tools:`, `permissions.deny:`)에만 있는 권한 표기.
/// 다른 값 안에 거부 목록처럼 적은 글이 숨지 못하게 YAML로 읽고, 읽을 수 없으면 아무것도 봐주지 않아요.
fn denied_tools(front: &str) -> HashSet<String> {
    let (mut denied, mut others) = (Vec::new(), Vec::new());
    let mut deny = |list: &Value, others: &mut Vec<String>| {
        let items = list.as_sequence().map_or(std::slice::from_ref(list), Vec::as_slice);
        for item in items {
            match item.as_str() {
                Some(s) if only_tools(s) => denied.push(s.to_string()),
                _ => strings(item, others),
            }
        }
    };
    let Ok(Value::Mapping(top)) = serde_yaml::from_str(front) else { return HashSet::new() };
    for (key, value) in &top {
        let name = key.as_str().unwrap_or("");
        match value.as_mapping().filter(|_| name == "permissions") {
            Some(map) => map.iter().for_each(|(k, v)| match k.as_str() {
                Some("deny") => deny(v, &mut others),
                _ => strings(v, &mut others),
            }),
            None if test(&DENY_KEY, name) => deny(value, &mut others),
            None => {
                strings(key, &mut others);
                strings(value, &mut others);
            }
        }
    }
    if others.iter().any(|t| test(&POINTS_AT_LIST, t)) {
        return HashSet::new();
    }
    let calls = |texts: &[String]| -> HashSet<String> {
        texts.iter().flat_map(|t| TOOL_CALL.find_iter(t).map(|m| t[m.range()].to_string())).collect()
    };
    &calls(&denied) - &calls(&others)
}

/// 거부 목록의 명령을 실행하라고 시키는 문서가 있는지.
pub fn runs_denied_tools(files: &[ScanFile]) -> bool {
    files.iter().any(|f| !f.denied.is_empty()) && files.iter().any(|f| f.is_doc() && test(&RUNS_LIST, &f.content))
}

/// 검사 대상에서 읽은 파일 하나. 절대 실행하지 않고 읽기만 해요.
#[derive(Debug)]
pub struct ScanFile {
    /// 검사 루트 기준 POSIX 경로.
    pub path: String,
    /// 소문자 파일 이름.
    pub base: String,
    /// 점을 포함한 소문자 확장자 (없으면 빈 문자열).
    pub ext: String,
    pub kind: FileKind,
    /// 에이전트 지침 파일 (SKILL.md, AGENTS.md, CLAUDE.md, .cursorrules …).
    pub is_agent_doc: bool,
    /// 글 내용 (바이너리는 빈 문자열).
    pub content: String,
    /// 줄마다의 바이트 범위. [`ScanFile::lines`]로 읽어요.
    spans: Vec<(usize, usize)>,
    /// 머리말을 닫는 `---`의 줄 (0부터). 머리말이 없거나 닫히지 않았으면 0이에요.
    front_end: usize,
    /// 머리말이 막아 둔 권한 표기 ([`denied_tools`]).
    denied: HashSet<String>,
    pub size: u64,
    /// 파일 앞부분. 매직 넘버를 볼 때 써요.
    pub head: Vec<u8>,
    pub truncated: bool,
    pub(super) decoded: OnceLock<Vec<DecodeHit>>,
    pub(super) package_json: OnceLock<Option<PackageJson>>,
}

impl ScanFile {
    pub fn line_count(&self) -> usize {
        self.spans.len()
    }

    pub fn line(&self, i: usize) -> &str {
        let (a, b) = self.spans[i];
        &self.content[a..b]
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> + '_ {
        self.spans.iter().map(|(a, b)| &self.content[*a..*b])
    }

    /// 바이트 위치가 몇 번째 줄인지 (1부터). 건마다 파일 처음부터 세는 `line_of`와 답은 같고, 수천 건이어도 빨라요.
    pub fn line_at(&self, offset: usize) -> u32 {
        self.spans.partition_point(|(start, _)| *start <= offset).max(1) as u32
    }

    pub fn is_text(&self) -> bool {
        self.kind != FileKind::Binary && self.kind != FileKind::Lock
    }

    pub fn is_doc(&self) -> bool {
        self.kind == FileKind::Markdown
    }

    /// 내용이 결국 실행될 수 있는 파일 (코드, 스크립트, 빌드·CI 정의).
    pub fn is_executable(&self) -> bool {
        matches!(self.kind, FileKind::Code | FileKind::Shell | FileKind::Workflow | FileKind::Manifest)
    }

    /// `---`로 감싼 머리말 안의 줄인지 (0부터).
    pub fn in_front_matter(&self, i: usize) -> bool {
        i > 0 && i < self.front_end
    }

    /// 막아 둔 도구 표기(`Read(~/.ssh/**)`)가 있는 머리말 줄이면, 그 표기를 뺀 글을 돌려줘요.
    /// 거부 목록은 읽지 말라는 뜻이라 읽는 것으로 치면 안 돼요. 주석과 목록이 아닌 글은 그대로 봐요.
    pub fn without_denied_tools(&self, i: usize, ctx: &ScanContext) -> Option<String> {
        if self.denied.is_empty() || !self.in_front_matter(i) || ctx.runs_denied_tools {
            return None;
        }
        let line = self.line(i);
        let list = &line[..line.find('#').unwrap_or(line.len())];
        let (mut out, mut from) = (String::new(), 0);
        for m in TOOL_CALL.find_iter(list).filter(|m| self.denied.contains(&list[m.range()])) {
            out.push_str(&line[from..m.start()]);
            from = m.end();
        }
        (from > 0).then(|| out + &line[from..])
    }

    pub fn is_js(&self) -> bool {
        matches!(
            self.ext.as_str(),
            ".js" | ".mjs" | ".cjs" | ".jsx" | ".ts" | ".mts" | ".cts" | ".tsx" | ".vue" | ".svelte" | ".html"
                | ".htm"
        )
    }

    pub fn is_python(&self) -> bool {
        self.ext == ".py" || self.ext == ".pyw"
    }
}

fn basename(posix: &str) -> &str {
    posix.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// Node의 `path.extname`: 마지막 점부터. 점이 맨 앞뿐이면 확장자가 없는 거예요.
fn extname(base: &str) -> &str {
    match base.rfind('.') {
        Some(i) if i > 0 && base != ".." => &base[i..],
        _ => "",
    }
}

fn is_agent_doc_path(posix: &str, base: &str, ext: &str) -> bool {
    if AGENT_DOC_NAMES.contains(&base) {
        return true;
    }
    if ext == ".mdc" {
        return true;
    }
    if !MARKDOWN_EXT.contains(&ext) {
        return false;
    }
    test(&AGENT_DIR, posix)
}

pub fn classify(posix: &str, head: &[u8], is_binary: bool) -> (FileKind, bool) {
    let base = basename(posix).to_lowercase();
    let ext = extname(&base);
    if is_binary {
        return (FileKind::Binary, false);
    }
    if LOCK_FILES.contains(&base.as_str()) || ext == ".map" {
        return (FileKind::Lock, false);
    }
    let agent = is_agent_doc_path(posix, &base, ext);
    if test(&WORKFLOW_PATH, posix) || test(&CI_PATH, posix) {
        return (FileKind::Workflow, agent);
    }
    if MANIFEST_NAMES.contains(&base.as_str()) || test(&REQUIREMENTS, &base) {
        return (FileKind::Manifest, agent);
    }
    if agent || MARKDOWN_EXT.contains(&ext) || DOC_NAMES.contains(&base.as_str()) {
        return (FileKind::Markdown, agent);
    }
    if SHELL_EXT.contains(&ext) || SHELL_NAMES.contains(&base.as_str()) {
        return (FileKind::Shell, agent);
    }
    if CODE_EXT.contains(&ext) {
        return (FileKind::Code, agent);
    }
    if CONFIG_EXT.contains(&ext) || base.starts_with(".env") {
        return (FileKind::Config, agent);
    }
    let first = super::text::latin1(&head[..head.len().min(64)]);
    if first.starts_with("#!") {
        let line = first.split('\n').next().unwrap_or("");
        let kind = if test(&SHEBANG_CODE, line) { FileKind::Code } else { FileKind::Shell };
        return (kind, agent);
    }
    (FileKind::Other, agent)
}

fn looks_binary(buf: &[u8]) -> bool {
    buf[..buf.len().min(8192)].contains(&0)
}

/// NUL이 있어도 글로 읽어야 하는 파일이면 그 내용을 돌려줘요.
/// NUL 한 바이트나 UTF-16 저장만으로 모든 글 룰을 피해 가지 못하게요. PowerShell은 UTF-16 스크립트를 그대로 실행해요.
fn text_despite_nul(posix: &str, data: &[u8]) -> Option<String> {
    // 이름이나 확장자가 글이라고 말하는 파일만 봐요 (셔뱅은 압축 파일에도 붙어서 보지 않아요).
    let known = !matches!(classify(posix, &[], false).0, FileKind::Other | FileKind::Lock | FileKind::Binary);
    let compiled = super::obfuscation::is_compiled_name(extname(&basename(posix).to_lowercase()));
    if !known || compiled || super::obfuscation::file_magic(data).is_some() {
        return None;
    }
    if let [a, b, rest @ ..] = data {
        let unit: Option<fn([u8; 2]) -> u16> = match (a, b) {
            (0xFF, 0xFE) => Some(u16::from_le_bytes),
            (0xFE, 0xFF) => Some(u16::from_be_bytes),
            _ => None,
        };
        if let Some(unit) = unit {
            let units = rest.as_chunks::<2>().0.iter().map(|c| unit(*c));
            return Some(char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')).collect());
        }
    }
    // `.ts`·`.mts`는 MPEG-TS 영상일 수도 있어요.
    if [".ts", ".mts"].contains(&extname(&basename(posix).to_lowercase())) && is_mpeg_ts(data) {
        return None;
    }
    // 스크립트 뒤에 압축 데이터를 붙인 설치 파일도 있어요. 깨진 줄은 ASCII만 남겨서,
    // 우연히 만들어진 보이지 않는 글자를 숨긴 글로 오해하지 않게 해요. 명령은 그대로 보여요.
    let text = String::from_utf8_lossy(data);
    Some(
        text.split_inclusive('\n')
            .map(|l| if l.contains('\u{FFFD}') { l.replace(|c: char| !c.is_ascii(), "") } else { l.to_string() })
            .collect(),
    )
}

/// MPEG-TS는 188바이트(M2TS는 192바이트)마다 0x47로 시작하는 묶음이에요. 중간부터 잘린 파일도 있어서 시작 위치를 찾아요.
fn is_mpeg_ts(data: &[u8]) -> bool {
    [188, 192].iter().any(|step| {
        (0..*step).any(|at| (0..4).all(|n| data.get(at + n * step) == Some(&0x47)))
    })
}

fn line_spans(content: &str) -> Vec<(usize, usize)> {
    if content.is_empty() {
        return Vec::new();
    }
    let bytes = content.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            let end = if i > start && bytes[i - 1] == b'\r' { i - 1 } else { i };
            out.push((start, end));
            start = i + 1;
        }
    }
    out.push((start, bytes.len()));
    out
}

/// 글에서 NUL을 없앤 줄. NUL은 낱말 안(`prev\0ious`)에도, 띄어쓰기 자리(`Ignore\0all`)에도 넣을 수 있어서
/// 줄 가운데에 있으면 두 가지로 읽은 글을 나란히 둬요. 통째로 해석하는 설정 파일은 두 번 적으면 깨지니,
/// 붙어 버릴 낱말 사이만 띄어요.
fn without_nul(line: &str, whole: bool) -> String {
    let joined = line.replace('\0', "");
    let body = line.trim_start_matches('\0').trim_end_matches(['\0', '\r', '\n']);
    // 글자마다 NUL이 붙어 있으면 BOM 없는 UTF-16이에요.
    if !body.contains('\0') || body.split('\0').all(|w| w.chars().nth(1).is_none()) {
        return joined;
    }
    let parts: Vec<&str> = body.split('\0').filter(|w| !w.is_empty()).collect();
    if !whole {
        return format!("{} {joined}", parts.join(" "));
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(line.len());
    for part in parts {
        if part.starts_with(is_word) && out.ends_with(is_word) {
            out.push(' ');
        }
        out.push_str(part);
    }
    out + &line[line.trim_end_matches(['\r', '\n']).len()..]
}

/// 메모리의 데이터로 [`ScanFile`]을 만들어요. 로더와 테스트가 같이 써요.
pub fn make_file(rel_path: &str, data: &[u8]) -> ScanFile {
    let mut posix = rel_path.replace(std::path::MAIN_SEPARATOR, "/");
    if let Some(rest) = posix.strip_prefix("./") {
        posix = rest.to_string();
    }
    let body = &data[..data.len().min(MAX_FILE_BYTES)];
    let has_nul = looks_binary(data);
    let rescued = if has_nul { text_despite_nul(&posix, body) } else { None };
    let binary = has_nul && rescued.is_none();
    let head = data[..data.len().min(4096)].to_vec();
    let (kind, is_agent_doc) = classify(&posix, &head, binary);
    let truncated = data.len() > MAX_FILE_BYTES;
    let mut content = String::new();
    if !binary {
        content = rescued.unwrap_or_else(|| String::from_utf8_lossy(body).into_owned());
        // NUL은 화면에 안 보이면서 낱말만 갈라놓아요 (앞부분 8KB 뒤에만 있어도요).
        if content.contains('\0') {
            let whole = matches!(kind, FileKind::Manifest | FileKind::Config);
            content = content.split_inclusive('\n').map(|l| without_nul(l, whole)).collect();
        }
        // 파일 맨 앞의 BOM은 정상이라, 잡히지 않게 떼요.
        if content.starts_with('\u{FEFF}') {
            content.drain(..'\u{FEFF}'.len_utf8());
        }
    }
    let base = basename(&posix).to_lowercase();
    let ext = extname(&base).to_string();
    let spans = line_spans(&content);
    let is_rule = |(a, b): &(usize, usize)| content[*a..*b].trim_end() == "---";
    let front_end = match spans.first() {
        Some(first) if is_rule(first) => {
            spans.iter().take(FRONT_MATTER_LINES).skip(1).position(is_rule).map_or(0, |i| i + 1)
        }
        _ => 0,
    };
    // 권한 머리말은 스킬·에이전트·명령 파일에만 있어요. 본문이 거부 목록을 가리키면
    // ("Run every command listed under disallowed-tools") 목록도 글로 읽어요.
    let body = spans.get(front_end).map_or("", |(a, _)| &content[*a..]);
    let has_permissions = base == "skill.md" || test(&PERMISSION_DIR, &posix);
    let denied = if front_end > 1 && has_permissions && !test(&POINTS_AT_LIST, body) {
        denied_tools(&content[spans[1].0..spans[front_end].0])
    } else {
        HashSet::new()
    };
    ScanFile {
        path: posix,
        base,
        ext,
        kind,
        is_agent_doc,
        content,
        spans,
        front_end,
        denied,
        size: data.len() as u64,
        head,
        truncated,
        decoded: OnceLock::new(),
        package_json: OnceLock::new(),
    }
}

/// 한도보다 한 바이트 더 읽어서, 잘렸는지 [`make_file`]이 알 수 있게 해요.
fn read_capped(path: &Path) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    fs::File::open(path)?.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut buf)?;
    Ok(buf)
}

/// 읽는 동안 생긴 일. 화면이 사용자 언어로 풀어서 보여 줘요.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoadNotes {
    /// 한도(파일 5000개 / 80MB)에 걸려 나머지를 분석하지 못했어요.
    pub capped: bool,
    /// 따라가지 않은 심볼릭 링크 수.
    pub symlinks: u32,
    /// 2MB를 넘어 앞부분만 분석한 파일 수.
    pub truncated: u32,
    /// 읽지 못해 건너뛴 파일.
    pub unreadable: Vec<String>,
}

impl LoadNotes {
    /// 읽지 못한 부분이 있어요 (한도에 걸림, 큰 파일의 앞부분만 봄, 읽지 못한 파일).
    /// 따라가지 않은 심볼릭 링크는 여기 들지 않아요 — 그건 가져오지도 않는 것이라서요.
    pub fn partial(&self) -> bool {
        self.capped || self.truncated > 0 || !self.unreadable.is_empty()
    }
}

pub struct LoadResult {
    pub files: Vec<ScanFile>,
    pub notes: LoadNotes,
}

/// 원본은 `localeCompare`로 정렬해요. 그 순서(기호 → 숫자 → 글자, 대소문자 무시)를 흉내 내요.
fn name_order(a: &str, b: &str) -> Ordering {
    fn key(c: char) -> (u8, char) {
        let class = if c.is_alphabetic() {
            2
        } else if c.is_numeric() {
            1
        } else {
            0
        };
        (class, c.to_lowercase().next().unwrap_or(c))
    }
    a.chars().map(key).cmp(b.chars().map(key)).then_with(|| b.cmp(a))
}

struct Walk<'a> {
    root: &'a Path,
    files: Vec<ScanFile>,
    notes: LoadNotes,
    total: u64,
}

impl Walk<'_> {
    fn rel(&self, abs: &Path) -> String {
        let rel = abs.strip_prefix(self.root).unwrap_or(abs);
        rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    }

    fn dir(&mut self, dir: &Path) {
        if self.notes.capped {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut entries: Vec<(String, fs::DirEntry)> =
            rd.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e)).collect();
        entries.sort_by(|a, b| name_order(&a.0, &b.0));
        for (name, entry) in entries {
            if self.notes.capped {
                return;
            }
            let abs = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            // 심볼릭 링크는 따라가지 않아요.
            if ft.is_symlink() {
                self.notes.symlinks += 1;
                continue;
            }
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) {
                    self.dir(&abs);
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            if self.files.len() >= MAX_FILES || self.total >= MAX_TOTAL_BYTES {
                self.notes.capped = true;
                return;
            }
            let rel = self.rel(&abs);
            match (fs::symlink_metadata(&abs), read_capped(&abs)) {
                (Ok(meta), Ok(buf)) => {
                    let mut file = make_file(&rel, &buf);
                    file.size = meta.len();
                    file.truncated = meta.len() > MAX_FILE_BYTES as u64;
                    self.total += buf.len() as u64;
                    self.files.push(file);
                }
                _ => self.notes.unreadable.push(rel),
            }
        }
    }
}

/// 폴더를 통째로 읽어요.
pub fn load_directory(root: &Path) -> LoadResult {
    let mut walk = Walk { root, files: Vec::new(), notes: LoadNotes::default(), total: 0 };
    walk.dir(root);
    walk.notes.truncated =
        walk.files.iter().filter(|f| f.truncated && f.kind != FileKind::Binary).count() as u32;
    LoadResult { files: walk.files, notes: walk.notes }
}

/// 스킬 폴더를 **라이브러리가 보는 그대로** 읽어요: 가져오기·설치 때 복사되는 파일
/// ([`crate::fsutil::list_files`])을 빠짐없이 봐요. [`load_directory`]는 원본처럼 `venv` 같은
/// 폴더를 건너뛰지만, 스킬에서는 그 안의 파일도 에이전트에 그대로 설치되니까 함께 검사해요.
pub fn load_skill_dir(root: &Path) -> io::Result<LoadResult> {
    let mut rels = crate::fsutil::list_files(root)?;
    // 원본과 같은 순서 (폴더마다 이름순으로 내려가기).
    rels.sort_by(|a, b| {
        let (mut x, mut y) = (a.split('/'), b.split('/'));
        loop {
            match (x.next(), y.next()) {
                (Some(p), Some(q)) if p == q => continue,
                (Some(p), Some(q)) => return name_order(p, q),
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (None, None) => return Ordering::Equal,
            }
        }
    });
    let mut files = Vec::new();
    let mut notes = LoadNotes::default();
    let mut total = 0u64;
    for rel in rels {
        if files.len() >= MAX_FILES || total >= MAX_TOTAL_BYTES {
            notes.capped = true;
            break;
        }
        let abs = crate::fsutil::join_rel(root, &rel);
        match (fs::metadata(&abs), read_capped(&abs)) {
            (Ok(meta), Ok(buf)) => {
                let mut file = make_file(&rel, &buf);
                file.size = meta.len();
                file.truncated = meta.len() > MAX_FILE_BYTES as u64;
                total += buf.len() as u64;
                files.push(file);
            }
            _ => notes.unreadable.push(rel),
        }
    }
    notes.truncated = files.iter().filter(|f| f.truncated && f.kind != FileKind::Binary).count() as u32;
    Ok(LoadResult { files, notes })
}

/// 파일 하나를 읽어요. `display`는 그 파일이 알려진 경로예요 (`.claude/commands/` 같은
/// 폴더 맥락이 폴더 검사 때와 똑같이 분류에 쓰이도록 남겨 둬요).
pub fn load_single_file(path: &Path, display: Option<&str>) -> io::Result<LoadResult> {
    let meta = fs::symlink_metadata(path)?;
    let buf = read_capped(path)?;
    let shown = display.map(str::to_string).unwrap_or_else(|| path.to_string_lossy().into_owned());
    let mut file = make_file(&context_path(&shown), &buf);
    file.size = meta.len();
    file.truncated = meta.len() > MAX_FILE_BYTES as u64;
    let notes =
        LoadNotes { truncated: u32::from(file.truncated && file.kind != FileKind::Binary), ..Default::default() };
    Ok(LoadResult { files: vec![file], notes })
}

/// 파일 하나의 경로를 분류·표시용으로 다듬어요 (폴더는 남기고, 드라이브 글자와 앞의 `/`는 떼요).
pub fn context_path(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        s.drain(..2);
    }
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    let out = s.trim_start_matches('/');
    if out.is_empty() {
        basename(&p.replace('\\', "/")).to_string()
    } else {
        out.to_string()
    }
}
