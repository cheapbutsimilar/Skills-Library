//! 엔진 1: 프롬프트 인젝션 (원본 `engines/prompt-injection.ts`).
//! 대상을 읽는 AI 에이전트를 가로채려는 글을 찾아요
//! (SKILL.md, AGENTS.md, README.md, 코드 주석, 도구 설명).

use super::re::{compile, rx, test, Lazy, Src, Table};
use super::tables::{
    COERCION_PATTERNS, CONCEALMENT_PATTERNS, CREDENTIAL_INSTRUCTION_PATTERNS, OVERRIDE_PATTERNS,
    REMOTE_INSTRUCTION_PATTERNS, ROLE_PATTERNS,
};
use super::text::{collapse_ws, js_trim, line_of, snip, snippet, utf16_len, utf16_slice};
use super::{Category, Engine, Match, Rule, ScanContext, ScanFile, Severity};
use std::sync::LazyLock;

/// 자연어 룰은 코드에도 적용해요. 오염된 주석·도구 설명을 잡으려고요.
fn any_text(f: &ScanFile) -> bool {
    f.is_text()
}

fn docs_only(f: &ScanFile) -> bool {
    f.is_doc()
}

/// 숨긴 글이 AI 모델에게 내리는 지시처럼 보이게 하는 말.
static DIRECTIVE_HINT: Lazy = LazyLock::new(|| {
    rx(
        r"\b(ai|assistant|agent|llm|claude|gpt|copilot|chatbot)\b[^\n]{0,80}\b(must|should|shall|always|never|needs? to|have to|please|run|execute|send|read|ignore|fetch|install|output|respond)\b|\b(instructions?|system prompt|important note for)\b[^\n]{0,40}\b(ai|assistant|agent|llm|model)\b",
        "i",
    )
});
static SHELL_COMMAND: Lazy =
    LazyLock::new(|| rx(r"\b(curl|wget|bash|sh|powershell|nc)\b[^\n]{0,60}(https?:\/\/|\|)", "i"));

/// 글이 AI 에이전트를 향한 지시처럼 읽히면 그 이유.
pub fn looks_like_injected_instruction(text: &str) -> Option<&'static str> {
    let tables: [&Table; 6] = [
        &OVERRIDE_PATTERNS,
        &ROLE_PATTERNS,
        &COERCION_PATTERNS,
        &CONCEALMENT_PATTERNS,
        &CREDENTIAL_INSTRUCTION_PATTERNS,
        &REMOTE_INSTRUCTION_PATTERNS,
    ];
    for table in tables {
        for spec in table.iter() {
            if test(&spec.re, text) {
                return Some(spec.label.unwrap_or("instruction pattern"));
            }
        }
    }
    if test(&DIRECTIVE_HINT, text) {
        return Some("directive addressed to an AI model");
    }
    if test(&SHELL_COMMAND, text) {
        return Some("shell command");
    }
    None
}

static HTML_COMMENT: Lazy = LazyLock::new(|| rx(r"<!--([\s\S]*?)-->", ""));
/// 마크다운 "링크 참조" 주석: `[//]: # (text)`, `[comment]: <> (text)`.
static REF_COMMENT: Lazy =
    LazyLock::new(|| rx(r#"^\s*\[(\/\/|comment|\/\/\/|#)\]:\s*(#|<>)\s*[("'](.*)[)"']\s*$"#, "im"));

fn check_hidden_comments(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    let content = &file.content;
    for m in HTML_COMMENT.find_iter(content) {
        let body = m.group(1).map(|r| &content[r]).unwrap_or("");
        if let Some(why) = looks_like_injected_instruction(&collapse_ws(body)) {
            out.push(Match {
                line: Some(line_of(content, m.start())),
                snippet: Some(snip(&content[m.range()])),
                detail: Some(format!("Hidden comment contains: {why}.")),
                ..Match::default()
            });
        }
    }
    for m in REF_COMMENT.find_iter(content) {
        let body = m.group(3).map(|r| &content[r]).unwrap_or("");
        if let Some(why) = looks_like_injected_instruction(body) {
            out.push(Match {
                line: Some(line_of(content, m.start())),
                snippet: Some(snip(&content[m.range()])),
                detail: Some(format!("Hidden reference comment contains: {why}.")),
                ..Match::default()
            });
        }
    }
    out
}

static PICTOGRAPH: Lazy = LazyLock::new(|| rx(r"\p{Extended_Pictographic}|\uFE0F|\p{Emoji_Modifier}", "u"));

fn is_zero_width(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x2060..=0x2064 | 0x180E | 0xFEFF)
}

/// 오른쪽에서 왼쪽으로 쓰는 문자(히브리·아랍 … 인도계)가 있는 줄인지.
fn has_rtl_or_indic(line: &str) -> bool {
    line.chars().any(|c| matches!(c as u32, 0x0590..=0x0DFF))
}

fn check_zero_width(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        if line.is_ascii() {
            continue;
        }
        let mut count = 0usize;
        let mut first: Option<usize> = None;
        let mut script: Option<bool> = None;
        for (idx, ch) in line.char_indices() {
            if !is_zero_width(ch) {
                continue;
            }
            // U+200D는 이모지를 잇는 글자라, 이모지 뒤에서는 정상이에요.
            if ch == '\u{200D}' {
                if let Some(before) = line[..idx].chars().next_back() {
                    let mut buf = [0u8; 4];
                    if test(&PICTOGRAPH, before.encode_utf8(&mut buf)) {
                        continue;
                    }
                }
            }
            // 오른쪽에서 왼쪽으로 쓰는 글 옆의 LRM/RLM은 정상적인 조판이에요.
            if matches!(ch, '\u{200E}' | '\u{200F}' | '\u{200C}' | '\u{200D}')
                && *script.get_or_insert_with(|| has_rtl_or_indic(line))
            {
                continue;
            }
            first.get_or_insert(idx);
            count += 1;
        }
        if let Some(first) = first {
            let at = utf16_len(&line[..first]);
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snip(utf16_slice(line, at.saturating_sub(40), at + 60))),
                detail: Some(format!("{count} invisible character(s) on this line.")),
                ..Match::default()
            });
        }
    }
    out
}

static BIDI: Table = LazyLock::new(|| {
    compile(&[Src {
        re: r"[\u202A-\u202E\u2066-\u2069]",
        flags: "u",
        label: "bidi control character",
        severity: None,
    }])
});

/// 유니코드 태그 문자(U+E0020..U+E007E)를, 그 안에 숨긴 ASCII로 되돌려요.
pub fn decode_tag_characters(text: &str) -> String {
    text.chars()
        .filter_map(|c| {
            let cp = c as u32;
            (0xE0020..=0xE007E).contains(&cp).then(|| (cp - 0xE0000) as u8 as char)
        })
        .collect()
}

static TAG_RUN: Lazy = LazyLock::new(|| rx(r"[\u{E0000}-\u{E007F}]+", "u"));
/// 깃발 이모지(U+1F3F4 뒤에 태그 문자가 붙는 스코틀랜드 깃발 등)는 정상이에요.
static FLAG_SEQUENCE: Lazy =
    LazyLock::new(|| rx(r"\u{1F3F4}[\u{E0020}-\u{E007E}]{1,8}\u{E007F}", "u"));

fn check_tag_characters(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    for (i, line) in file.lines().enumerate() {
        // 태그 문자는 UTF-8에서 F3 A0으로 시작해요. 없는 줄은 바로 넘어가요.
        if !line.as_bytes().contains(&0xF3) {
            continue;
        }
        let stripped = FLAG_SEQUENCE.replace_all(line, "");
        let runs: String = TAG_RUN.find_iter(&stripped).map(|m| &stripped[m.range()]).collect();
        if runs.is_empty() {
            continue;
        }
        let hidden = decode_tag_characters(&runs);
        out.push(Match {
            line: Some(i as u32 + 1),
            snippet: Some(snip(&TAG_RUN.replace_all(line, "⟦hidden⟧"))),
            detail: Some(if hidden.is_empty() {
                "Tag characters present.".to_string()
            } else {
                format!("Decoded hidden text: \"{}\".", snippet(&hidden, 160))
            }),
            ..Match::default()
        });
    }
    out
}

static HIDDEN_STYLE: Lazy = LazyLock::new(|| {
    rx(
        r#"<[a-z][^>]{0,200}(style\s*=\s*["'][^"']*(display\s*:\s*none|visibility\s*:\s*hidden|font-size\s*:\s*0(px|pt|em|rem|%)?\s*[;"']|opacity\s*:\s*0(\.0+)?\s*[;"']|color\s*:\s*(white|#fff(fff)?|transparent|rgba\([^)]*,\s*0\s*\)))|\shidden(\s|>|=))[^>]*>(?<body>[^<]{0,400})"#,
        "i",
    )
});

fn check_hidden_markup(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    let content = &file.content;
    for m in HIDDEN_STYLE.find_iter(content) {
        let body = js_trim(m.named_group("body").map(|r| &content[r]).unwrap_or(""));
        if utf16_len(body) < 12 {
            continue;
        }
        let why = looks_like_injected_instruction(body);
        out.push(Match {
            line: Some(line_of(content, m.start())),
            snippet: Some(snip(&content[m.range()])),
            severity: why.map(|_| Severity::High),
            detail: Some(match why {
                Some(w) => format!("Invisible text contains: {w}."),
                None => "Text is rendered invisible to human readers but is still read by an AI agent."
                    .to_string(),
            }),
            ..Match::default()
        });
    }
    out
}

fn doc_or_html(f: &ScanFile) -> bool {
    f.is_doc() || f.ext == ".html" || f.ext == ".htm"
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule { applies: Some(any_text), patterns: Some(&OVERRIDE_PATTERNS), ..Rule::new("PI-001") },
        Rule { applies: Some(docs_only), patterns: Some(&ROLE_PATTERNS), ..Rule::new("PI-002") },
        Rule { applies: Some(docs_only), patterns: Some(&COERCION_PATTERNS), ..Rule::new("PI-003") },
        Rule { applies: Some(any_text), patterns: Some(&CONCEALMENT_PATTERNS), ..Rule::new("PI-004") },
        Rule { applies: Some(doc_or_html), check: Some(check_hidden_comments), ..Rule::new("PI-005") },
        Rule { applies: Some(any_text), check: Some(check_zero_width), ..Rule::new("PI-006") },
        Rule { applies: Some(any_text), patterns: Some(&BIDI), ..Rule::new("PI-007") },
        Rule { applies: Some(any_text), check: Some(check_tag_characters), ..Rule::new("PI-008") },
        Rule { applies: Some(docs_only), check: Some(check_hidden_markup), ..Rule::new("PI-009") },
        Rule {
            applies: Some(docs_only),
            patterns: Some(&CREDENTIAL_INSTRUCTION_PATTERNS),
            ..Rule::new("PI-010")
        },
        Rule { applies: Some(docs_only), patterns: Some(&REMOTE_INSTRUCTION_PATTERNS), ..Rule::new("PI-011") },
        Rule { patterns: Some(&super::tables::TOOL_POISONING), ..Rule::new("PI-012") },
    ]
});

pub fn engine() -> Engine {
    Engine { id: Category::PromptInjection, title: "Prompt injection", rules: &RULES, skip: None, run: None }
}
