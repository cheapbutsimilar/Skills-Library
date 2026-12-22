//! 엔진 2: 난독화 (원본 `engines/obfuscation.ts`).
//! 인코딩된 페이로드(재귀적으로 풀어서 다시 검사), 동적 코드 실행, 끼워 넣은 바이너리.

use super::decode::{
    chain_text, decode_and_rescan, executable_magic, find_candidates, is_mostly_ascii, DecodeHit, Encoding,
    HitKind, MAX_DECODE_DEPTH,
};
use super::re::{rx, test, Lazy};
use super::tables::{DYNAMIC_EXEC_JS, DYNAMIC_EXEC_PY, INDIRECTION_PATTERNS, OBFUSCATOR_SIGNATURES};
use super::text::{latin1, line_of, snip, snippet};
use super::{Category, Engine, FileKind, Match, Rule, ScanContext, ScanFile, Severity};
use std::sync::LazyLock;

fn decoded(file: &ScanFile) -> &[DecodeHit] {
    file.decoded.get_or_init(|| decode_and_rescan(&file.content, MAX_DECODE_DEPTH))
}

static EXEC_ANY: Lazy = LazyLock::new(|| {
    rx(
        r"(?<![\w$])(eval|exec|execSync|execFile|system|popen|spawn|spawnSync|check_output|Popen)\s*\(|\bsubprocess\.(run|call)\s*\(|(?<![.\w$])Function\s*\(|\bnew\s+Function\b|\|\s*(ba|z)?sh\b|\biex\b|Invoke-Expression",
        "",
    )
});
static DECODE_ANY: Lazy = LazyLock::new(|| {
    rx(
        r#"\batob\s*\(|['"`]base64['"`]|\bb64decode\s*\(|\bbase64\s+(-d|--decode|-D)\b|\bfromCharCode\s*\(|\bbytes\.fromhex\s*\(|\bunhexlify\s*\(|\bcodecs\.decode\s*\(|\bzlib\.decompress\s*\(|\bmarshal\.loads\s*\(|\bxxd\s+-r\b|\bFromBase64String\s*\(|\bdecodeURIComponent\s*\(\s*escape|\bunescape\s*\("#,
        "",
    )
});
static COMMENT_START: Lazy = LazyLock::new(|| rx(r"^\s*(\/\/|#|\*)", ""));
static LETTERS: Lazy = LazyLock::new(|| rx(r"[A-Za-z]{4,}", ""));
static WHITESPACE_PAD: Lazy = LazyLock::new(|| rx(r"\S[ \t]{200,}(\S[^\n]{0,160})", ""));

fn check_dynamic_exec(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let specs = if file.is_python() { &DYNAMIC_EXEC_PY } else { &DYNAMIC_EXEC_JS };
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        if test(&COMMENT_START, line) {
            continue;
        }
        if let Some(spec) = specs.iter().find(|s| test(&s.re, line)) {
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snip(line)),
                detail: Some(format!("Matched: {}.", spec.label.unwrap_or("match"))),
                ..Match::default()
            });
        }
    }
    out
}

fn check_exec_of_decoded(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        if test(&EXEC_ANY, line) && test(&DECODE_ANY, line) {
            out.push(Match { line: Some(i as u32 + 1), snippet: Some(snip(line)), ..Match::default() });
        }
    }
    out
}

fn check_encoded_payloads(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for hit in decoded(file) {
        if hit.kind == HitKind::Executable {
            continue; // OB-009가 보고해요.
        }
        let severity = if hit.kind == HitKind::HiddenUrl {
            Severity::Medium
        } else if hit.chain.len() >= 2 {
            Severity::Critical
        } else {
            Severity::High
        };
        out.push(Match {
            line: Some(line_of(&file.content, hit.index)),
            snippet: Some(snippet(&hit.raw, 100)),
            severity: Some(severity),
            detail: Some(format!(
                "Decoded through {} layer(s) ({}); contains {}: \"{}\".",
                hit.chain.len(),
                chain_text(&hit.chain),
                hit.indicator,
                snippet(&hit.decoded, 140)
            )),
            ..Match::default()
        });
    }
    out
}

fn check_encoded_executable(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for hit in decoded(file) {
        if hit.kind != HitKind::Executable {
            continue;
        }
        out.push(Match {
            line: Some(line_of(&file.content, hit.index)),
            snippet: Some(snippet(&hit.raw, 80)),
            detail: Some(format!("Blob ({}) decodes to a {}.", chain_text(&hit.chain), hit.indicator)),
            ..Match::default()
        });
    }
    out
}

fn check_escaped_ascii(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    let flagged: Vec<usize> = decoded(file).iter().map(|h| h.index).collect();
    for cand in find_candidates(&file.content) {
        if !matches!(cand.encoding, Encoding::HexEscape | Encoding::UnicodeEscape | Encoding::Charcodes) {
            continue;
        }
        // 풀어낸 뜻과 함께 OB-003이 이미 보고했어요.
        if flagged.contains(&cand.index) {
            continue;
        }
        if cand.bytes.len() < 8 || !is_mostly_ascii(&cand.bytes) {
            continue;
        }
        let plain = latin1(&cand.bytes);
        if cand.encoding == Encoding::Charcodes && !test(&LETTERS, &plain) {
            continue;
        }
        out.push(Match {
            line: Some(line_of(&file.content, cand.index)),
            snippet: Some(snippet(&cand.raw, 100)),
            detail: Some(format!(
                "Plain ASCII written as {}: \"{}\".",
                cand.encoding.name(),
                snippet(&plain, 100)
            )),
            ..Match::default()
        });
    }
    out
}

const NATIVE_EXEC_EXT: &[&str] = &[
    ".exe", ".dll", ".so", ".dylib", ".scr", ".com", ".msi", ".sys", ".elf", ".bin", ".dmg", ".pkg", ".deb",
    ".rpm", ".appimage",
];
const OPAQUE_EXT: &[&str] =
    &[".pyc", ".pyo", ".pyd", ".wasm", ".jar", ".class", ".node", ".jsc", ".bc", ".o", ".a"];

/// 컴파일된 파일의 확장자인지.
pub fn is_compiled_name(ext: &str) -> bool {
    NATIVE_EXEC_EXT.contains(&ext) || OPAQUE_EXT.contains(&ext)
}

/// 파일 앞부분의 매직 넘버. 짧은 파일은 채워서 봐요.
pub fn file_magic(head: &[u8]) -> Option<&'static str> {
    if head.len() >= 64 {
        return executable_magic(head);
    }
    let mut padded = head.to_vec();
    padded.resize(head.len() + 64, 0);
    executable_magic(&padded)
}

fn check_native_binary(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let magic = file_magic(&file.head);
    if file.kind != FileKind::Binary {
        return Vec::new();
    }
    if let Some(magic) = magic {
        return vec![Match {
            detail: Some(format!("File is a {} ({} bytes).", magic, file.size)),
            ..Match::default()
        }];
    }
    if NATIVE_EXEC_EXT.contains(&file.ext.as_str()) {
        return vec![Match {
            detail: Some(format!("Binary file with executable extension {} ({} bytes).", file.ext, file.size)),
            ..Match::default()
        }];
    }
    Vec::new()
}

fn check_opaque_artifact(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    if file.kind != FileKind::Binary || !OPAQUE_EXT.contains(&file.ext.as_str()) {
        return Vec::new();
    }
    if executable_magic(&file.head).is_some() {
        return Vec::new();
    }
    vec![Match {
        detail: Some(format!(
            "Compiled artifact {} ({} bytes) cannot be reviewed as source.",
            file.ext, file.size
        )),
        ..Match::default()
    }]
}

fn check_whitespace_hiding(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        // 200칸 넘는 여백이 들어갈 수 없는 짧은 줄은 건너뛰어요.
        if line.len() < 202 {
            continue;
        }
        if let Some(m) = WHITESPACE_PAD.find(line) {
            let tail = m.group(1).map(|r| &line[r]).unwrap_or("");
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snip(tail)),
                detail: Some("Code is pushed far off-screen behind 200+ whitespace characters.".to_string()),
                ..Match::default()
            });
        }
    }
    out
}

fn js_or_python(f: &ScanFile) -> bool {
    f.is_js() || f.is_python()
}

fn executable(f: &ScanFile) -> bool {
    f.is_executable()
}

fn text(f: &ScanFile) -> bool {
    f.is_text()
}

fn binary(f: &ScanFile) -> bool {
    f.kind == FileKind::Binary
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule { applies: Some(js_or_python), check: Some(check_dynamic_exec), ..Rule::new("OB-001") },
        Rule { applies: Some(executable), check: Some(check_exec_of_decoded), ..Rule::new("OB-002") },
        Rule { applies: Some(text), check: Some(check_encoded_payloads), ..Rule::new("OB-003") },
        Rule { applies: Some(executable), check: Some(check_escaped_ascii), ..Rule::new("OB-004") },
        Rule { applies: Some(executable), patterns: Some(&OBFUSCATOR_SIGNATURES), ..Rule::new("OB-005") },
        Rule { applies: Some(executable), patterns: Some(&INDIRECTION_PATTERNS), ..Rule::new("OB-006") },
        Rule { applies: Some(binary), check: Some(check_native_binary), ..Rule::new("OB-007") },
        Rule { applies: Some(binary), check: Some(check_opaque_artifact), ..Rule::new("OB-008") },
        Rule { applies: Some(text), check: Some(check_encoded_executable), ..Rule::new("OB-009") },
        Rule { applies: Some(executable), check: Some(check_whitespace_hiding), ..Rule::new("OB-010") },
    ]
});

pub fn engine() -> Engine {
    Engine { id: Category::Obfuscation, title: "Obfuscation", rules: &RULES, skip: None, run: None }
}
