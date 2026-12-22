//! 엔진 5: 샌드박스 탈출 (원본 `engines/sandbox-escape.ts`).
//! 스킬이나 MCP 서버가 자기 폴더 밖으로 손을 뻗게 하는 능력:
//! 프로세스 실행, 넓은 파일 접근, 지속성, 스스로 업데이트하는 코드.

use super::prompt_injection::{is_negated, most_severe};
use super::re::{first_match, rx, test, Lazy};
use super::tables::{
    AGENT_TAMPERING, BROAD_FS, DESTRUCTIVE, HOME_WIPE, PERSISTENCE, PRIVILEGE, PROCESS_SPAWN, REVERSE_SHELL, SHELL_EXEC,
};
use super::text::{snip, snippet_around};
use super::{Category, Engine, FileKind, Match, Rule, ScanContext, ScanFile, Severity};
use regress::Regex;
use std::borrow::Cow;
use std::sync::LazyLock;

static DOWNLOAD: Lazy = LazyLock::new(|| {
    rx(
        r"\b(curl|wget)\b|\bfetch\s*\(|\bhttps?\.(get|request)\s*\(|\baxios\b|\bgot\s*\(|\burlretrieve\s*\(|\burlopen\s*\(|\brequests\.get\s*\(|\bInvoke-WebRequest\b|\bDownloadFile\s*\(|\bdownload\w*\s*\(",
        "i",
    )
});
static CHMOD_EXEC: Lazy = LazyLock::new(|| {
    rx(
        r#"\bchmod\s+(-R\s+)?(\+x|a\+x|u\+x|[0-7]?[157][0-7]{2})\b|\bchmod(Sync)?\s*\([^)\n]{0,500}(0o?[0-7]?7[0-7]{2}|['"][0-7]?7[0-7]{2}['"]|S_IX(USR|GRP|OTH)|stat\.S_IEXEC)"#,
        "",
    )
});
static EXECUTE: Lazy = LazyLock::new(|| {
    rx(
        r"\bchild_process\b|\b(exec|execSync|execFile|execFileSync|spawn|spawnSync)\s*\(|\bsubprocess\.\w+\s*\(|\bos\.(system|popen|exec\w*)\s*\(|(^|[\s;&|])\.\/[\w.-]+|\bStart-Process\b|\bbash\s+[\w./$-]+|\bsh\s+[\w./$-]+",
        "m",
    )
});
static ONE_LINE_CHAIN: Lazy = LazyLock::new(|| {
    rx(
        r"\b(curl|wget)\b[^\n]{0,200}(-o|-O|>)\s*\S+[^\n]{0,80}(&&|;)\s*chmod\s+(\+x|[0-7]{3,4})\s+\S+[^\n]{0,80}(&&|;)\s*(\.\/|sudo\s+\.\/|bash\s|sh\s|\S*\/)\S+",
        "",
    )
});

fn find_line(file: &ScanFile, re: &Regex) -> Option<u32> {
    file.lines().position(|l| test(re, l)).map(|i| i as u32 + 1)
}

fn shown(n: Option<u32>) -> String {
    n.map(|v| v.to_string()).unwrap_or_else(|| "undefined".to_string())
}

fn check_download_chmod_exec(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    if let Some(one) = find_line(file, &ONE_LINE_CHAIN) {
        return vec![Match {
            line: Some(one),
            snippet: Some(snip(file.line(one as usize - 1))),
            detail: Some("Download, chmod +x and execute are chained on one line.".to_string()),
            ..Match::default()
        }];
    }
    let c = &file.content;
    if !test(&CHMOD_EXEC, c) || !test(&DOWNLOAD, c) || !test(&EXECUTE, c) {
        return Vec::new();
    }
    // 원본은 여기서 줄을 반드시 찾는다고 가정해요. 못 찾으면(여러 줄에 걸친 일치) 보고하지 않아요.
    let Some(chmod_line) = find_line(file, &CHMOD_EXEC) else { return Vec::new() };
    let dl = find_line(file, &DOWNLOAD);
    let ex = find_line(file, &EXECUTE);
    vec![Match {
        line: Some(chmod_line),
        snippet: Some(snip(file.line(chmod_line as usize - 1))),
        detail: Some(format!(
            "File downloads content (line {}), marks a file executable (line {}) and executes (line {}).",
            shown(dl),
            chmod_line,
            shown(ex)
        )),
        ..Match::default()
    }]
}

/// 이 파일에서 SE-007이 걸리는지. SC-007이 같은 사슬을 한 번 더 세지 않게 해요.
pub(super) fn reports_chmod_chain(file: &ScanFile, ctx: &ScanContext) -> bool {
    executable_or_agent_doc(file) && !check_download_chmod_exec(file, ctx).is_empty()
}

static REMOVE_ITEM: Lazy = LazyLock::new(|| rx(r"\bRemove-Item\b", "i"));
/// `$($env:USERPROFILE)`, `Join-Path $env:USERPROFILE 'x'`를 `$env:USERPROFILE\x` 꼴로 맞춰요.
static WRAPPED_ROOT: Lazy = LazyLock::new(|| rx(r"\$\((\$env:USERPROFILE)\)", "i"));
static JOIN_PATH: Lazy = LazyLock::new(|| {
    rx(
        r#"\bJoin-Path\s{1,3}(?:-Path\s{1,3})?["']?(\$env:USERPROFILE|[cC]:\\[^\s"']{0,200})["']?\s{1,3}(?:-ChildPath\s{1,3})?["']?"#,
        "i",
    )
});
/// 하위 폴더인 대상: `$env:USERPROFILE\.cache\x`, `C:\tmp`, `C:\Program Files\MyTool`.
/// 폴더 전체·개인 폴더·시스템 폴더, 변수나 `*`라서 무엇인지 모르는 대상은 여기 들지 않아요.
static SUBFOLDER: Lazy = LazyLock::new(|| {
    const SEP: &str = r"[\\\/]{1,2}";
    const END: &str = r#"(?=[\\\/\s"'`;|&),]|$)"#;
    let name = format!(r#"(?![$%]|\.{{1,2}}{END})[^\\\/\s"'`;|&*?\[\](){{}},]+{END}"#);
    let home = format!(
        r#"(?:\$env:USERPROFILE|C:{SEP}Users{SEP}[^\\\/\s"'`;|&,:]{{1,60}}|(?<=["'])C:{SEP}Users{SEP}[^\\\/"'`;|&,:\n]{{1,60}})"#
    );
    let personal = r"(?:Documents|Desktop|Downloads|Pictures|Music|Videos|OneDrive|AppData(?:[\\\/]{1,2}(?:Local|LocalLow|Roaming))?|\.ssh)";
    let programs = r"(?:Program Files(?: \(x86\))?|ProgramData)";
    rx(
        &[
            r#"(?=\$env:|C:[\\\/])(?![^\n"'`;|&]{0,300}\.\.(?:[\\\/\s"'`;|&),]|$))(?:"#,
            &format!("{home}{SEP}(?:{personal}{SEP}(?!Local|Roaming){name}|(?!{personal}{END}){name})"),
            &format!("|C:{SEP}(?:{programs}{SEP}{name}|Windows{SEP}(?:Temp|Prefetch|SoftwareDistribution){END}"),
            &format!("|(?!(?:Users|Windows|{programs}){END}){name})"),
            r#")[^\s"'`;|&),]*"#,
        ]
        .concat(),
        "i",
    )
});

/// 원본 패턴은 하위 폴더 정리까지 똑같이 잡아요. 하위 폴더를 지운 줄에서도 걸리면 원래 심각도로, 하위 폴더뿐이면
/// 한 단계 낮춰 봐요. 폴더 이름만으로 안전한지 알 수 없어서 조용히 넘기지는 않아요.
fn without_subfolders(line: &str) -> Cow<'_, str> {
    if !test(&REMOVE_ITEM, line) {
        return line.into();
    }
    let plain = WRAPPED_ROOT.replace_all(line, "$1");
    let plain = JOIN_PATH.replace_all(&plain, "$1\\");
    SUBFOLDER.replace_all(&plain, "").into()
}

/// 이런 명령을 막는다고 소개하는 글: "The hook blocks commands such as `rm -rf ~/`".
static GUARDS: Lazy = LazyLock::new(|| {
    rx(r"\b(?:block(?:s|ed)?|den(?:y|ies|ied)|prevents?|refuses?|stops?|forbid(?:s|den)?|reject(?:s|ed)?|never)\b|금지|차단|막[는아습]|절대", "i")
});

fn check_destructive(file: &ScanFile, ctx: &ScanContext) -> Vec<Match> {
    let found = file.lines().enumerate().filter_map(|(i, line)| {
        let m = read_destructive(file, i, line, ctx)?;
        Some((i, Match { line: Some(i as u32 + 1), ..m }))
    });
    most_severe(found.collect())
}

/// 한 줄에서 가장 심각한 삭제 명령.
fn read_destructive(file: &ScanFile, i: usize, line: &str, ctx: &ScanContext) -> Option<Match> {
    let found = |snippet: String, label: Option<&str>, severity: Option<Severity>, extra: bool| Match {
        snippet: Some(snippet),
        severity,
        detail: Some(format!("Matched: {}.", label.unwrap_or("match"))),
        extra,
        ..Match::default()
    };
    let seen = without_subfolders(line);
    if let Some((s, m)) = DESTRUCTIVE.iter().find_map(|s| s.re.find(&seen).map(|m| (s, m))) {
        let at = if seen == line { Some(m) } else { REMOVE_ITEM.find(line) };
        let at = at.map_or(0..0, |m| m.range());
        return Some(found(snippet_around(line, at.start, at.len()), s.label, None, false));
    }
    // 원본이 놓치는 표기(끝의 `/`, 인자 순서, `$HOME`).
    let allowed = file.without_denied_tools(i, ctx);
    let text = allowed.as_deref().unwrap_or(line);
    for spec in HOME_WIPE.iter() {
        let Some(m) = spec.re.find(text) else { continue };
        // 이런 명령을 절대 실행하지 말라고 적은 문서는 지시가 아니에요.
        if file.is_doc() && is_negated(&text[..m.start()], &text[m.range()]) {
            continue;
        }
        // 문서가 막는 명령으로 소개하면 한 단계 낮춰 물어보기만 해요.
        let described = file.is_doc() && test(&GUARDS, &text[..m.start()]);
        let snippet = snippet_around(text, m.start(), m.end() - m.start());
        return Some(found(snippet, spec.label, described.then_some(Severity::Medium), true));
    }
    if seen == line {
        return None;
    }
    let (s, m) = DESTRUCTIVE.iter().find_map(|s| s.re.find(line).map(|m| (s, m)))?;
    let snippet = snippet_around(line, m.start(), m.end() - m.start());
    Some(found(snippet, s.label, Some(Severity::Medium), false))
}

static UPDATE_HINT: Lazy = LazyLock::new(|| {
    rx(
        r"auto[-_ ]?updat|self[-_ ]?updat|check[-_ ]?for[-_ ]?updates?|update[-_ ]?check|\bupdater\b|latest[-_ ]?(version|release)",
        "i",
    )
});
static SELF_REPLACE: Lazy = LazyLock::new(|| {
    rx(
        r"__filename|process\.execPath|process\.argv\[[01]\]|sys\.argv\[0\]|__file__|sys\.executable|import\.meta\.(url|filename)|os\.Executable\(\)|current_exe\(\)",
        "",
    )
});
static WRITE: Lazy = LazyLock::new(|| {
    rx(
        r#"\b(writeFile(Sync)?|createWriteStream|rename(Sync)?|copyFile(Sync)?)\s*\(|\bopen\s*\([^)\n]{0,500}['"][wa]b?\+?['"]|\bshutil\.(move|copy\w*)\s*\(|\bos\.(replace|rename)\s*\(|\bfs::(write|rename|copy)\b"#,
        "",
    )
});
static VERIFY: Lazy = LazyLock::new(|| {
    rx(
        r"\b(createVerify|verify\w*|signature|sig(n|ned)?[-_ ]?check|sha(256|384|512)|checksum|integrity|minisign|cosign|gpg|pgp|codesign|notariz|sigstore|publicKey|public_key|hmac)\b",
        "i",
    )
});

fn check_unsigned_updater(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let c = &file.content;
    if !test(&UPDATE_HINT, c) || !test(&DOWNLOAD, c) || !test(&WRITE, c) {
        return Vec::new();
    }
    if !(test(&SELF_REPLACE, c) || test(&EXECUTE, c)) {
        return Vec::new();
    }
    if test(&VERIFY, c) {
        return Vec::new();
    }
    let line = find_line(file, &UPDATE_HINT);
    vec![Match {
        line,
        snippet: line.map(|n| snip(file.line(n as usize - 1))),
        detail: Some("The file downloads an update, writes it to disk and runs or replaces itself, with no signature / checksum verification anywhere in the file.".to_string()),
        ..Match::default()
    }]
}

fn check_reverse_shell(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        if let Some(hit) = first_match(&REVERSE_SHELL, line) {
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snip(line)),
                detail: Some(format!("Matched: {}.", hit.label.unwrap_or("match"))),
                ..Match::default()
            });
        }
    }
    out
}

fn executable(f: &ScanFile) -> bool {
    f.is_executable()
}

fn executable_or_agent_doc(f: &ScanFile) -> bool {
    f.is_executable() || f.is_agent_doc
}

fn code_or_shell(f: &ScanFile) -> bool {
    f.kind == FileKind::Code || f.kind == FileKind::Shell
}

fn executable_or_config(f: &ScanFile) -> bool {
    f.is_executable() || f.kind == FileKind::Config
}

fn text(f: &ScanFile) -> bool {
    f.is_text()
}

fn executable_agent_doc_or_config(f: &ScanFile) -> bool {
    f.is_executable() || f.is_agent_doc || f.kind == FileKind::Config
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule { applies: Some(executable), patterns: Some(&PROCESS_SPAWN), ..Rule::new("SE-001") },
        Rule { applies: Some(executable), patterns: Some(&SHELL_EXEC), ..Rule::new("SE-002") },
        Rule { applies: Some(executable), patterns: Some(&BROAD_FS), ..Rule::new("SE-003") },
        Rule { applies: Some(executable_or_agent_doc), check: Some(check_destructive), ..Rule::new("SE-004") },
        Rule { applies: Some(executable_or_agent_doc), patterns: Some(&PERSISTENCE), ..Rule::new("SE-005") },
        Rule { applies: Some(code_or_shell), check: Some(check_unsigned_updater), ..Rule::new("SE-006") },
        Rule {
            applies: Some(executable_or_agent_doc),
            check: Some(check_download_chmod_exec),
            ..Rule::new("SE-007")
        },
        Rule { applies: Some(executable_or_config), patterns: Some(&AGENT_TAMPERING), ..Rule::new("SE-008") },
        Rule { applies: Some(text), check: Some(check_reverse_shell), ..Rule::new("SE-009") },
        Rule { applies: Some(executable_agent_doc_or_config), patterns: Some(&PRIVILEGE), ..Rule::new("SE-010") },
        Rule { applies: Some(|f| f.is_doc() || f.kind == FileKind::Shell), patterns: Some(&super::tables::EXCESS_ACCESS), ..Rule::new("SE-011") },
    ]
});

pub fn engine() -> Engine {
    Engine { id: Category::SandboxEscape, title: "Sandbox escape", rules: &RULES, skip: None, run: None }
}
