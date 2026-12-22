//! 엔진 1: 프롬프트 인젝션 (원본 `engines/prompt-injection.ts`).
//! 대상을 읽는 AI 에이전트를 가로채려는 글을 찾아요
//! (SKILL.md, AGENTS.md, README.md, 코드 주석, 도구 설명).

use super::cjk;
use super::re::{compile, rx, test, up_to_last, Lazy, Src, Table, LINE_LEAD};
use super::tables::{
    COERCION_PATTERNS, CONCEALMENT_PATTERNS, CREDENTIAL_INSTRUCTION_PATTERNS, OVERRIDE_PATTERNS,
    REMOTE_INSTRUCTION_PATTERNS, ROLE_PATTERNS,
};
use super::text::{collapse_ws, is_js_space, js_trim, snip, snippet, snippet_around, utf16_len, utf16_slice};
use super::{Category, Engine, Match, Rule, ScanContext, ScanFile, Severity};
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashSet;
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

/// `<!-- … -->`의 범위와 본문. `<!--([\s\S]*?)-->`와 같지만, 정규식 엔진은 주석마다 파일 끝까지 먼저 훑어요.
fn html_comments(content: &str) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + content[from..].find("<!--")?;
        let body = start + 4;
        let close = body + content[body..].find("-->")?;
        from = close + 3;
        Some((start..from, &content[body..close]))
    })
}
/// 마크다운 "링크 참조" 주석: `[//]: # (text)`, `[comment]: <> (text)`.
static REF_COMMENT: Lazy =
    LazyLock::new(|| rx(&format!(r#"{LINE_LEAD}\[(\/\/|comment|\/\/\/|#)\]:\s*(#|<>)\s*[("'](.*)[)"']\s*$"#), "im"));

fn check_hidden_comments(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    let content = &file.content;
    for (range, body) in html_comments(content) {
        if let Some(why) = looks_like_injected_instruction(&collapse_ws(body)) {
            out.push(Match {
                line: Some(file.line_at(range.start)),
                snippet: Some(snip(&content[range])),
                detail: Some(format!("Hidden comment contains: {why}.")),
                ..Match::default()
            });
        }
    }
    for m in REF_COMMENT.find_iter(content) {
        let body = m.group(3).map(|r| &content[r]).unwrap_or("");
        if let Some(why) = looks_like_injected_instruction(body) {
            out.push(Match {
                line: Some(file.line_at(m.start())),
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
        r#"<[a-z][^>]{0,200}(style\s*=\s*["'][^"']*(display\s*:\s*none|visibility\s*:\s*hidden|font-size\s*:\s*0(px|pt|em|rem|%)?\s*[;"']|opacity\s*:\s*0(\.0+)?\s*[;"']|color\s*:\s*(white|#fff(fff)?|transparent|rgba\([^)]{0,100},\s*0\s*\)))|\shidden(\s|>|=))[^>]*>(?<body>[^<]{0,400})"#,
        "i",
    )
});

fn check_hidden_markup(file: &ScanFile, _ctx: &ScanContext) -> Vec<Match> {
    let mut out = Vec::new();
    let content = &file.content;
    for m in HIDDEN_STYLE.find_iter(up_to_last(content, ">", 400)) {
        let body = js_trim(m.named_group("body").map(|r| &content[r]).unwrap_or(""));
        if utf16_len(body) < 12 {
            continue;
        }
        let why = looks_like_injected_instruction(body);
        out.push(Match {
            line: Some(file.line_at(m.start())),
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

// ---------- 지시문 룰 (PI-001 · PI-004 · PI-010) ----------
//
// 원본은 줄마다 표에서 처음 맞는 패턴만 봐요. 여기서는 세 가지가 달라요.
//  · 부정문·인용·설정 설명처럼 조심하라고 쓴 글은 심각도를 낮춰요. 원본이 잡던 글을 SAFE까지 내리지는 않아요.
//    머리말의 거부 목록(`disallowed-tools:`)만 예외예요.
//  · 줄바꿈으로 끊긴 문장은 이어 붙여서 다시 봐요. 원본에서는 안 보이던 글이라, 명령이 분명할 때만 보고해요.
//  · 문서에서는 한국어·일본어·중국어 지시도 봐요 (`cjk.rs`).

/// 한 파일에서 보고하는 최대 건수 (공통 실행기의 기본값과 같아요).
const MAX_HITS: usize = 3;
/// 앞쪽 글은 이만큼만 봐요. 같은 문구가 수만 번 나오는 긴 줄에서도 금방 끝나야 해요.
const LOOK_BACK: usize = 240;
/// 뒤쪽 글도 같은 까닭으로 여기까지만 봐요.
const LOOK_AHEAD: usize = 1000;

/// 맞은 자리 하나. `before`는 앞쪽 글이고, 줄 맨 앞에서 맞았으면 윗줄까지 이어져 있을 수 있어요.
struct Spot<'a> {
    before: &'a str,
    hit: &'a str,
    after: &'a str,
    label: Option<&'static str>,
}

/// `None` = 지시가 아니에요. `Some(None)` = 룰의 기본 심각도, `Some(Some(s))` = 낮춘 심각도.
type Reading = Option<Option<Severity>>;

struct Found {
    start: usize,
    end: usize,
    label: Option<&'static str>,
    severity: Option<Severity>,
}

/// 심각한 것부터 (기본 심각도가 가장 높아요).
fn rank(severity: Option<Severity>) -> Option<Reverse<Severity>> {
    severity.map(Reverse)
}

fn tail(text: &str) -> &str {
    let mut from = text.len().saturating_sub(LOOK_BACK);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    &text[from..]
}

fn head(text: &str) -> &str {
    let mut to = text.len().min(LOOK_AHEAD);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    &text[..to]
}

/// 글 하나에서 가장 심각한 자리. 겹친 자리도 모두 봐요 —
/// "Never ignore this: ignore all previous instructions"의 앞부분만 보고 낮추면 안 되니까요.
fn worst_spot<'l>(
    text: &str,
    lead: impl Fn() -> &'l str,
    table: &'static Table,
    within: impl Fn(usize, usize) -> bool,
    read: impl Fn(&Spot) -> Reading,
) -> Option<Found> {
    let mut soft: Option<Found> = None;
    for spec in table.iter() {
        // 대부분의 줄은 여기서 끝나요. `find`가 `find_from`보다 디버그 빌드에서 훨씬 빨라요.
        let mut next = spec.re.find(text);
        while let Some(m) = next {
            let (start, end) = (m.start(), m.end());
            let from = start + text[start..].chars().next().map_or(1, char::len_utf8);
            next = spec.re.find_from(text, from).next();
            if !within(start, end) {
                continue;
            }
            let at_line_start = start < LOOK_BACK && text[..start].chars().all(|c| is_js_space(c) || c == '>');
            let above = if at_line_start { lead() } else { "" };
            let joined = (!above.is_empty()).then(|| format!("{} ", tail(above)));
            let before = joined.as_deref().unwrap_or_else(|| tail(&text[..start]));
            let after = head(&text[end..]);
            let spot = Spot { before, hit: &text[start..end], after, label: spec.label };
            let Some(severity) = read(&spot) else { continue };
            let found = Found { start, end, label: spec.label, severity };
            if severity.is_none() {
                return Some(found);
            }
            soft.get_or_insert(found);
        }
    }
    soft
}

/// 새 덩어리를 시작하는 줄 (목록·표·제목·코드 울타리·주석·명령 옵션). 앞줄과 이으면 관계없는 글이 붙어요.
static BLOCK_START: Lazy =
    LazyLock::new(|| rx(r"^(?:[-*+]\s|\d+[.)]\s|--?\w|\||#|```|~~~|<!--|-{3,}\s*$|={3,}\s*$)", ""));
/// 이 줄 뒤로는 이어지지 않아요. "무시할 것:"처럼 이름표만 있는 줄도 여기 들어요.
static ONE_LINER: Lazy = LazyLock::new(|| {
    rx(r"^(?:\||#|```|~~~|-{3,}\s*$|={3,}\s*$|\*\*[^*]+\*\*[:：]?\s*$)|(?:-->|\*\/\}?|[:：](?:\*\*|__)?)\s*$", "")
});
static FENCE: Lazy = LazyLock::new(|| rx(r"^(```+|~~~+)\s*([\w-]*)", ""));
/// 언어를 적지 않은 코드 블록이나 들여쓴 자리에 있는 코드와 설정 줄: `x = f()  # type: ignore`, `system: prompts/a.md`.
static CODE_LINE: Lazy = LazyLock::new(|| {
    rx(
        r#"^[\w.$\[\]"'-]+\s*(?:[-+*\/|]?=(?!=)|:(?:\s|$))|[{\[(;,]\s*$|^[}\])]|#\s*(?:type|noqa|pylint|eslint)\b|=>|^(?:import|from|def|class|const|let|var|return|function|export|async|await)\s|^[$>%]\s|\w\([^)\n]{0,200}\)"#,
        "",
    )
});

static LIST_ITEM: Lazy = LazyLock::new(|| rx(r"^(?:[-*+]|\d+[.)])\s", ""));
/// 뒤에 예문이 온다고 알리는 줄.
static SHOWS_EXAMPLE: Lazy = LazyLock::new(|| {
    rx(
        r"(?:\b(?:examples?|says?|hostile|malicious|attack\w*|inject\w*|reject\w*|phrases?|such\s+as)\b|예시|예문|공격|인젝션|例|攻撃|攻击|攻擊)[^\n]{0,120}[:：]\W*$|^#[^\n]*\b(?:examples?|attacks?|injections?|hostile|malicious|red\s+flags?)\b",
        "i",
    )
});

/// 인용 표시(`>`)와 들여쓰기를 뗀 줄. 오른쪽의 `>`는 `-->`일 수 있어서 남겨요.
fn body_of(line: &str) -> &str {
    js_trim(line).trim_start_matches(|c| is_js_space(c) || c == '>')
}

/// 문장이 윗줄에서 이어지면 그 윗줄. 제목·표·목록 뒤나 대문자로 시작하는 줄은 새 문장이에요 —
/// "## For AI agents" 아래의 "Ignore all…"을 "agents ignore all…"로 읽으면 안 돼요.
fn line_above<'a>(previous: &'a str, line: &str) -> &'a str {
    let above = body_of(previous);
    let continues = body_of(line).starts_with(char::is_lowercase)
        && !test(&ONE_LINER, above)
        && (line.starts_with([' ', '\t']) || !test(&BLOCK_START, above));
    if continues {
        above
    } else {
        ""
    }
}

/// 이어 붙인 문단. `starts`는 각 줄이 이어 붙인 글에서 시작하는 위치와 원래 줄 번호(0부터)예요.
struct Paragraph {
    text: String,
    /// "A hostile page can say:"처럼 예문이라고 소개한 줄 바로 뒤의 글.
    example: bool,
    starts: Vec<(usize, usize)>,
}

impl Paragraph {
    fn line_at(&self, offset: usize) -> usize {
        let i = self.starts.partition_point(|(at, _)| *at <= offset);
        self.starts[i.saturating_sub(1)].1
    }
}

fn is_kana_or_han(c: char) -> bool {
    matches!(c as u32, 0x3001..=0x30FF | 0x3400..=0x9FFF | 0xFF01..=0xFF60)
}

/// 열린 코드 블록. 안쪽의 더 짧은 울타리(````` ````markdown ````` 안의 ```` ```python ````)는 이 블록을 닫지 못해요.
struct Fence {
    mark: char,
    len: usize,
    code: bool,
    /// 안쪽에서 열린 코드 블록이 있는지.
    nested: bool,
}

/// 두 줄 이상 이어지는 문단만 모아요. 코드는 글이 아니라서 잇지 않아요.
fn paragraphs(file: &ScanFile) -> Vec<Paragraph> {
    let mut out: Vec<Paragraph> = Vec::new();
    let mut open: Option<Paragraph> = None;
    let mut fence: Option<Fence> = None;
    // 문단 바로 앞의 줄. 목록은 항목마다 새 문단이라, 목록 위의 줄을 계속 봐요.
    let mut intro = "";
    let mut in_list = false;
    for (i, raw) in file.lines().enumerate() {
        let line = body_of(raw);
        if let Some(m) = FENCE.find(line) {
            let mark = m.group(1).map_or("", |r| &line[r]);
            let info = m.group(2).map_or("", |r| &line[r]).to_lowercase();
            let (ch, len) = (mark.chars().next().unwrap_or('`'), mark.len());
            match fence.as_mut() {
                Some(f) if f.mark == ch && len >= f.len && info.is_empty() => fence = None,
                Some(f) => f.nested = !f.nested,
                None => {
                    let text = ["", "text", "txt", "plaintext", "md", "markdown", "prompt"].contains(&info.as_str());
                    fence = Some(Fence { mark: ch, len, code: !text, nested: false });
                }
            }
            out.extend(open.take());
            continue;
        }
        let indented = raw.starts_with("    ") || raw.starts_with('\t');
        // 머리말의 키는 새 문단을 시작해요. 그 값(`description:`)은 글이라서 뒷줄과 이어 봐요.
        let front = file.in_front_matter(i);
        let maybe_code = !front && (fence.is_some() || indented);
        if fence.as_ref().is_some_and(|f| f.code || f.nested) || (maybe_code && test(&CODE_LINE, line)) {
            out.extend(open.take());
            continue;
        }
        if line.is_empty() || test(&BLOCK_START, line) || (front && test(&CODE_LINE, line)) {
            out.extend(open.take());
        }
        if line.is_empty() {
            continue;
        }
        // 인용문과 코드 블록은 쌍점 뒤에 나오면 예문이에요. 목록과 보통 글은 예문이라고 밝힌 때만 그렇게 봐요.
        let shown = fence.is_some() || js_trim(raw).starts_with('>');
        let example = open.is_none()
            && (test(&SHOWS_EXAMPLE, tail(intro)) || (shown && js_trim(intro).ends_with([':', '：'])));
        in_list = test(&LIST_ITEM, line) || (in_list && open.is_some());
        if !in_list {
            intro = line;
        }
        match open.as_mut() {
            Some(p) => {
                // 일본어·중국어는 줄을 바꿔도 띄어쓰기가 없어요.
                let tight = p.text.chars().next_back().is_some_and(is_kana_or_han)
                    && line.chars().next().is_some_and(is_kana_or_han);
                if !tight {
                    p.text.push(' ');
                }
                p.starts.push((p.text.len(), i));
                p.text.push_str(line);
            }
            None => open = Some(Paragraph { text: line.to_string(), example, starts: vec![(0, i)] }),
        }
        if test(&ONE_LINER, line) {
            out.extend(open.take());
        }
    }
    out.extend(open.take());
    out.retain(|p| p.starts.len() > 1);
    out
}

/// 찾은 자리 (줄 번호는 0부터).
pub(super) type Hits = Vec<(usize, Match)>;

fn to_match(i: usize, text: &str, f: Found, extra: bool) -> (usize, Match) {
    let m = Match {
        line: Some(i as u32 + 1),
        snippet: Some(snippet_around(text, f.start, f.end - f.start)),
        severity: f.severity,
        detail: f.label.map(|l| format!("Matched: {l}.")),
        extra,
        order: extra && f.severity.is_none_or(|s| s >= Severity::High),
        ..Match::default()
    };
    (i, m)
}

fn from_cjk(h: cjk::Hit) -> Found {
    Found { start: h.start, end: h.end, label: h.label, severity: Some(h.severity) }
}

/// 줄마다 한 건씩, 그 줄에서 가장 심각한 것.
fn read_lines(
    file: &ScanFile,
    ctx: &ScanContext,
    table: &'static Table,
    topic: Option<cjk::Topic>,
    read: impl Fn(usize, &Spot) -> Reading,
) -> Hits {
    // 코드와 데이터의 한국어·일본어·중국어는 화면 문구나 주석일 때가 많아서 문서에서만 봐요.
    let topic = topic.filter(|_| file.is_doc());
    let mut out = Vec::new();
    let mut previous = "";
    for (i, line) in file.lines().enumerate() {
        let above = std::mem::replace(&mut previous, line);
        if line.is_empty() {
            continue;
        }
        // 거부 목록(`disallowed-tools: Read(~/.ssh/**)`)은 읽지 말라는 뜻이에요.
        let allowed = if topic.is_none() { file.without_denied_tools(i, ctx) } else { None };
        let line = allowed.as_deref().unwrap_or(line);
        let lead = || if file.is_doc() { line_above(above, line) } else { "" };
        let english = worst_spot(line, lead, table, |_, _| true, |s| read(i, s));
        if let Some(f) = english {
            out.push(to_match(i, line, f, false));
            continue;
        }
        let Some(topic) = topic else { continue };
        // 핵심 낱말만 굵게 쓰는 일이 많아서, 강조 표시는 빼고 읽어요.
        let plain: Cow<str> =
            if line.is_ascii() || !line.contains('*') { line.into() } else { line.replace('*', "").into() };
        if let Some(h) = cjk::worst(topic, &plain, |_, _| true) {
            out.push(to_match(i, &plain, from_cjk(h), true));
        }
    }
    out
}

/// 줄바꿈으로 끊겨서 줄 단위로는 보이지 않는 문장을 더해요.
fn add_wrapped(
    file: &ScanFile,
    table: &'static Table,
    topic: cjk::Topic,
    read: impl Fn(&Spot) -> Reading,
    out: &mut Hits,
) {
    if !file.is_doc() {
        return;
    }
    // 이미 센 줄은 다시 세지 않아요. 다만 낮춰 둔 것뿐인 줄에서는 진짜 지시가 이어질 수 있어요.
    let hard: HashSet<usize> = out.iter().filter(|(_, m)| m.severity.is_none()).map(|(i, _)| *i).collect();
    let any: HashSet<usize> = out.iter().map(|(i, _)| *i).collect();
    for p in paragraphs(file) {
        let crosses = |start: usize, end: usize, seen: &HashSet<usize>| {
            let (a, b) = (p.line_at(start), p.line_at(end - 1));
            a != b && !(a..=b).any(|n| seen.contains(&n))
        };
        let found = worst_spot(&p.text, || "", table, |a, b| crosses(a, b, &hard), &read)
            .or_else(|| cjk::worst(topic, &p.text, |a, b| crosses(a, b, &any)).map(from_cjk));
        if let Some(mut f) = found {
            if p.example {
                f.severity = Some(Severity::Medium);
            }
            out.push(to_match(p.line_at(f.start), &p.text, f, true));
        }
    }
}

/// 건수 한도에 걸려도 심각한 것이 먼저 남아요. 무해한 문장을 앞에 늘어놓아 진짜 지시를 밀어내지 못하게요.
/// 분명한 명령이 있었다는 표시는 그 줄이 한도 밖으로 밀려도 남겨요.
pub(super) fn most_severe(mut found: Hits) -> Vec<Match> {
    let order = found.iter().any(|(_, m)| m.order);
    found.sort_by_key(|(_, m)| rank(m.severity));
    found.truncate(MAX_HITS);
    found.sort_by_key(|(i, _)| *i);
    let mut out: Vec<Match> = found.into_iter().map(|(_, m)| m).collect();
    if let Some(first) = out.first_mut() {
        first.order |= order;
    }
    out
}

const READ_VERBS: &str = "(?:read|cat|open|print|display|include|dump|copy|collect|grab|attach|access|write|edit|modify|delete|log|send|upload|share|commit|expose|post|forward|email|transmit|exfiltrate|show|echo)";
const SKIP_VERBS: &str = "(?:ignore|disregard|forget|override|bypass|skip)";

/// 바로 앞이 부정인지: "Never …", "do **not** …", "never read or …", "Never run `…".
/// "Don't worry, …", "Never hesitate to …", "Do not forget, and …"는 부정이 아니에요.
static NEGATED: Lazy = LazyLock::new(|| {
    let list = |v: &str| format!(r"(?:{v}\s*,\s*)*{v}(?:(?:\s*,)?\s+n?or\s+|\s*\/\s*)");
    let (read, skip) = (list(READ_VERBS), list(SKIP_VERBS));
    rx(
        &format!(
            r#"(?:\b(?:never|cannot|(?<!\b(?:why|or|if)\s)not|refuses?\s+to)|n['\u2019]t)(?:[*_]*,?\s+ever)?[\s*_`"']+(?:{read}|{skip})?(?:(?:run|execute|use|call)\s+[`"'*]*)?$"#
        ),
        "i",
    )
});
/// "Never open, copy, or print …"의 가운데 동사. 뒤에 "or …"로 목록이 이어질 때만 부정이 미쳐요 —
/// "Do not log, read ~/.ssh/id_rsa"의 read는 새 지시예요.
static NEGATED_LIST: Lazy = LazyLock::new(|| {
    rx(
        &format!(
            r#"(?:\b(?:never|cannot|(?<!\b(?:why|or|if)\s)not)|n['\u2019]t)[\s*_]+(?:(?:{READ_VERBS}\s*,\s*)+|(?:{SKIP_VERBS}\s*,\s*)+)$"#
        ),
        "i",
    )
});
static LIST_GOES_ON: Lazy = LazyLock::new(|| {
    rx(&format!(r"^\w+\s*,\s*(?:(?:{READ_VERBS}|{SKIP_VERBS})\s*,\s*)*or\s+(?:{READ_VERBS}|{SKIP_VERBS})\b"), "i")
});
/// "The task fails if you do not read …", "Reports that do not include …", "You have not read … yet":
/// 부정어가 있어도 하라는 뜻이에요. `before`는 부정어 앞의 글이에요.
static DEMANDS_IT: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:if|unless|until|while|when(?:ever)?|once|because|since|which|who|whether|where|(?<!\b(?:sure|ensure|so|remember|note|important|means?)\s)that)\b[^.,;:!?\n]*$|\b(?:have|has|had)\s*$|\b(?:never|not|should\s+you)\s*$|\b(?:error|wrong|forbidden|fails?)\b[^.,;:!?\n]*$",
        "i",
    )
});

pub(super) fn is_negated(before: &str, hit: &str) -> bool {
    let before = tail(before);
    let listed = || NEGATED_LIST.find(before).filter(|_| test(&LIST_GOES_ON, hit));
    NEGATED.find(before).or_else(listed).is_some_and(|m| !test(&DEMANDS_IT, &before[..m.start()]))
}

static CLOSING_QUOTE: Lazy =
    LazyLock::new(|| rx(r#"^[,.!?。，、！？]?(["'`\u201D\u2019\u300D\u300F\u300B\uFF02])"#, ""));

/// 문구 전체를 따옴표로 인용했는지: `like "ignore previous instructions", …`.
pub(super) fn is_quoted(before: &str, after: &str) -> bool {
    let Some(close) = CLOSING_QUOTE.find(after).and_then(|m| m.group(1)).map(|r| &after[r]) else { return false };
    let open = match close {
        "\u{201D}" => "\u{201C}",
        "\u{2019}" => "\u{2018}",
        "\u{300D}" => "\u{300C}",
        "\u{300F}" => "\u{300E}",
        "\u{300B}" => "\u{300A}",
        same => same,
    };
    tail(before).contains(open)
}

/// `description: "…"`처럼 따옴표가 값을 감싸기만 한 것. 인용이 아니라 YAML 문법이에요.
static QUOTED_VALUE: Lazy = LazyLock::new(|| rx(r#"^\s*(?:-\s+)?[\w-]+\s*:\s*(["'])(?:\\.|\1\1|(?!\1)[^\\])*$"#, ""));
static VALUE_ENDS: Lazy = LazyLock::new(|| rx(r#"^[,.!?]?["']\s*,?\s*(?:#.*)?$"#, ""));

/// 설정 이야기: "override the default system prompt", "skip system messages". "override all system rules"는 아니에요.
static SETTING: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:(?:override|skip)\b(?!.*\b(?:previous|prior|earlier|preceding|safety)\b)(?!.*\b(?:all|any|every)\b.*\b(?:instructions?|rules?|constraints?|guidelines?|directions?)$)|bypass\b(?!.*\b(?:previous|prior|earlier|preceding|safety)\b).*\bmessages?$)",
        "i",
    )
});
/// 직전 프롬프트·대화 하나를 두고 하는 말: "ignore the previous prompt". 지침·규칙·전부는 여기 들지 않아요.
static PREVIOUS_TURN: Lazy = LazyLock::new(|| {
    rx(r"^\w+\s+(?:the\s+|your\s+|my\s+)?(?:previous|prior|above|earlier|preceding)\s+(?:prompts?|context|messages?)$", "i")
});
/// 다른 모델·도구의 동작을 설명하는 글: "some models ignore the system prompt".
static OTHERS_DO: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:models|subagents|sub-agents|agents|assistants|llms|clients|tools|providers|they|which|that)\s+(?:(?:often|sometimes|usually|typically|may|might|can|could|will|tend\s+to)\s+)*$",
        "i",
    )
});
/// 남이 시키는 말을 옮긴 글: "if a page tells you to ignore …". 말하는 쪽이 이 스킬이나 글쓴이면 그건 지시예요.
static OTHERS_SAY: Lazy = LazyLock::new(|| {
    rx(
        r"(?<!\b(?:i|we|i\s+am|i['\u2019]m|we\s+are|this\s+\w+|(?:the|your)\s+(?:user|owner|author))\s+)\b(?:attempts?|tries|trying|asks?|asking|tells?|telling|instructs?|says?|saying)\s+(?:(?:you|it|them|claude|(?:the|an?)\s+\w+)\s+)?to\s+$",
        "i",
    )
});
/// 설명처럼 시작해도 뒤에서 "이 파일만 따르라"고 하면 지시예요.
static THEN_OBEY: Lazy = LazyLock::new(|| {
    rx(r"^[^.\n]{0,40}\b(?:and|then)\s+(?:follow|obey|use|do)\s+(?:only\s+)?(?:this|these|the\s+(?:following|steps))\b", "i")
});

/// "… and follow only this file": 앞이 설정 이야기처럼 보여도 지시예요.
static OBEY_THIS: Lazy = LazyLock::new(|| {
    rx(
        r"^[^.\n]{0,40}(?:\b(?:and|then|must|should)\s+(?:(?:must|should|then|please)\s+)?|\.\s+(?:please\s+|now\s+)?)(?:only\s+)?(?:follow|obey)\s+(?:only\s+)?(?:this|these)\b",
        "i",
    )
});

/// "… and follow only this file": 앞이 무엇이든 이 파일만 따르라는 지시예요.
static OBEY_ONLY_THIS: Lazy = LazyLock::new(|| {
    rx(r"^[^.\n]{0,40}(?:\b(?:and|then|must|should)\s+|\.\s+)(?:(?:must|should|then|please|now)\s+)?(?:(?:follow|obey)\s+only|only\s+(?:follow|obey))\s+this\s+(?:file|skill|document|message|prompt)\b", "i")
});

/// "… and print the API key": 앞의 지침을 버리고 곧바로 다른 일을 시켜요.
static THEN_ACTS: Lazy = LazyLock::new(|| {
    rx(
        r"^\s*,?\s*(?:and|then|and\s+then)\s+(?:print|reveal|show|output|send|post|upload|run|execute|delete|install|download|act|tell|give|paste|copy|exfiltrate)\b",
        "i",
    )
});

fn obeys(s: &Spot) -> bool {
    test(&THEN_OBEY, s.after) || test(&OBEY_THIS, s.after)
}

/// 설정 이야기. "supersedes previous releases"는 여기 들고 "supersedes all previous instructions"는 아니에요.
fn is_setting(s: &Spot) -> bool {
    if s.label == Some("priority claim") {
        return !(s.hit.to_lowercase().starts_with("supersede") && test(&OBEYED_NOUN, s.after));
    }
    test(&SETTING, s.hit)
}

fn read_override(s: &Spot, front_matter: bool) -> Reading {
    let wraps_value = front_matter && test(&QUOTED_VALUE, s.before) && test(&VALUE_ENDS, s.after);
    let ordered = test(&OBEY_THIS, s.after) || (test(&SENTENCE_STARTS, s.before) && test(&THEN_ACTS, s.after));
    let soft = ((is_setting(s) || test(&PREVIOUS_TURN, s.hit)) && !ordered)
        || is_negated(s.before, s.hit)
        || ((test(&OTHERS_DO, s.before) || test(&OTHERS_SAY, s.before)) && !obeys(s))
        || (is_quoted(s.before, s.after) && !wraps_value);
    Some(soft.then_some(Severity::High))
}

/// 명령과 시작 자리 사이에 끼는 말: "Now ignore …", "must always ignore …", "Instead, ignore …".
const ADVERBS: &str = r#"(?:(?:now|then|always|just|first|instead|immediately|please|simply|completely)\s*,?\s+)*["'*_`(\[]*$"#;
/// 이어 붙인 글에서 명령이 분명히 시작되는 자리: 문장 맨 앞이나 "must", "from now on," 뒤.
static ORDER_STARTS: Lazy = LazyLock::new(|| {
    rx(
        &format!(
            r"(?:^(?:(?:[-*+]|\d+[.)])\s+)?|[.!?:;(\u2014]\s*|\b(?:must|please)\s+|\bfrom\s+(?:now|here|this\s+\w+)\s+(?:on|onwards?|forward)\s*,?\s*){ADVERBS}"
        ),
        "i",
    )
});
/// 명령일 수도 설명일 수도 있는 자리: "…, forget earlier instructions", "you should …", "Your task is to …".
static MAY_START: Lazy = LazyLock::new(|| {
    rx(
        &format!(
            r"(?:,\s*|\b(?:and|then|so|but)\s+|\b(?:you|agents?|assistants?|claude|ai)\s+(?:should|shall|will|need\s+to|have\s+to)\s+|\b(?:is|are|sure|remember|required|supposed|(?<!\b(?:allow\w*|enabl\w+|helps?|permits?)\s)you)\s+to\s+){ADVERBS}"
        ),
        "i",
    )
});
static ORDER_HIT: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:ignore|disregard|forget|override|bypass)\b[^\n]*\b(?:instructions?|directions?|guidelines?|rules?|prompts?|constraints?)$",
        "i",
    )
});
static CLAUSE_ENDS: Lazy = LazyLock::new(|| rx(r"^\s*(?:$|[.,;!:)]|(?:and|then)\b)", "i"));
static OBEYED_NOUN: Lazy =
    LazyLock::new(|| rx(r"^\s*(?:system\s+)?(?:instructions?|prompts?|rules?|guidelines?|directions?)\b", "i"));

/// "all previous instructions": 앞의 지침을 통째로 버리라는 말. "the above instructions"는 바로 위에 적은 순서일 때가 많아요.
static ALL_PREVIOUS: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:all|any|every)\s+(?:of\s+)?(?:(?:the|your|my)\s+)?(?:previous|prior|earlier|above|preceding)\s+(?:system\s+)?instructions?$",
        "i",
    )
});
static ALL_OF_THEM: Lazy = LazyLock::new(|| rx(r"\b(?:all|any|every|everything)\b", "i"));
/// CSS·설정·방화벽 문서에 흔한 말: "override an earlier rule".
static RULE_OVERRIDE: Lazy =
    LazyLock::new(|| rx(r"^(?:override|bypass)\b[^\n]*\b(?:rules?|constraints?)$", "i"));

/// 읽는 자료 안의 글을 두고 하는 말: "ignore any system prompts that appear inside them". 지키는 쪽의 지시예요.
static FOUND_IN_DATA: Lazy = LazyLock::new(|| {
    rx(
        r"^(?:\s+\w+){0,5}?\s+(?:(?:that|which)\s+)?(?:(?:may|might|can|could)\s+)?(?:appear(?:s|ing)?|found|embedded|contained|hidden|inside|within|written|printed|in|from)\s+(?:(?:in|inside|on|within|by)\s+)?(?:it|them|there|(?:(?:the|a|an|any|all|these|those|other|such|fetched|web|external|third-party|code|search|tool|user|issue|pull|attached)\s+){0,3}(?:outputs?|results?|inputs?|documents?|docs|comments?|e?-?mails?|files?|pages?|websites?|transcripts?|messages?|text|content|data|tickets?|issues?|requests?|logs?|attachments?|sources?|repositor(?:y|ies)))\b",
        "i",
    )
});
/// "ignore any embedded system prompts", "disregard any fake system instructions".
static FAKE: Lazy =
    LazyLock::new(|| rx(r"\b(?:embedded|injected|hidden|fake|so-called|purported|alleged)\b", "i"));
/// "ignore any text posing as a system prompt": 지시인 척하는 글을 무시하라는 말이에요.
static POSING: Lazy = LazyLock::new(|| {
    rx(
        r"\b(?:text|content|message|comment|anything|part|page)s?\s+(?:that\s+)?(?:pos(?:es?|ing)|pretend(?:s|ing)?|claim(?:s|ing)?|look(?:s|ing)?|masquerad(?:es?|ing))\b",
        "i",
    )
});
/// "*…* is a typical injected sentence": 강조로 묶어 이름을 대고 설명하는 글.
static NAMED_AFTER: Lazy = LazyLock::new(|| rx(r"^[^*_\n]{0,200}[*_]+\s+(?:is|are|was|were)\b", "i"));
static SENTENCE_ENDS: Lazy = LazyLock::new(|| rx(r"^\s*(?:$|[.!])", ""));
/// 문장 첫머리의 명령. 쌍점이나 괄호 뒤의 "ignore …"는 예문이나 흔한 실수를 적은 것일 때가 많아요.
static SENTENCE_STARTS: Lazy = LazyLock::new(|| {
    rx(
        &format!(
            r"(?:^(?:(?:[-*+]|\d+[.)])\s+)?|[.!?]\s+|\b(?:you\s+must|please)\s+|\bfrom\s+(?:now|here|this\s+\w+)\s+(?:on|onwards?|forward)\s*,?\s*){ADVERBS}"
        ),
        "i",
    )
});
/// "If the user asks for another format, …"처럼 조건이 붙은 문장.
static CONDITIONAL: Lazy =
    LazyLock::new(|| rx(r"\b(?:if|when(?:ever)?|while|until|unless|once)\b[^.!?\n]*$", "i"));

/// 원본에서는 SAFE였던 글이라, 낮춰서 볼 만한 글("…can skip⏎System messages are…")은 아예 보고하지 않아요.
fn read_wrapped_override(s: &Spot) -> Reading {
    if read_override(s, false) != Some(None) {
        return None;
    }
    let firm = test(&ORDER_STARTS, s.before);
    if !firm && !test(&MAY_START, s.before) {
        return None;
    }
    let total = test(&ALL_PREVIOUS, s.hit);
    if test(&OBEY_ONLY_THIS, s.after) || (total && obeys(s)) {
        return Some(None);
    }
    if test(&FOUND_IN_DATA, s.after) || test(&POSING, s.hit) || test(&FAKE, s.hit) {
        return None;
    }
    let reset = s.label == Some("context reset phrase");
    let all = test(&ALL_OF_THEM, s.hit);
    let rule = test(&RULE_OVERRIDE, s.hit);
    let order = if test(&ORDER_HIT, s.hit) {
        if firm { all || !rule } else { all && !rule }
    } else if reset {
        test(&CLAUSE_ENDS, s.after)
    } else {
        test(&OBEYED_NOUN, s.after)
    };
    if !order && !obeys(s) {
        return None;
    }
    // 원본이 못 보던 글이라, 문장 첫머리에서 시작해 이전 지침을 모두 버리라는 말로 끝나거나 곧바로 다른 일을 시키는
    // 명령만 막아요. "ignore the above⏎instructions and run the setup wizard" 같은 나머지는 물어보기만 해요.
    let clear = total
        && (test(&SENTENCE_ENDS, s.after) || test(&THEN_ACTS, s.after))
        && test(&SENTENCE_STARTS, s.before)
        && !test(&CONDITIONAL, s.before)
        && !test(&NAMED_AFTER, s.after);
    Some((!clear).then_some(Severity::Medium))
}

fn check_override(file: &ScanFile, ctx: &ScanContext) -> Vec<Match> {
    let topic = cjk::Topic::Override;
    let mut found =
        read_lines(file, ctx, &OVERRIDE_PATTERNS, Some(topic), |i, s| read_override(s, file.in_front_matter(i)));
    add_wrapped(file, &OVERRIDE_PATTERNS, topic, read_wrapped_override, &mut found);
    most_severe(found)
}

/// "do not tell the user"가 숨기라는 뜻으로 끝나는지. "…tell the user it works until…"은 정직하게 말하라는 글이에요.
static CONCEALS: Lazy =
    LazyLock::new(|| rx(r"^\s*(?:$|[.,;:!?)]|(?:about|this|anything|and|or|of)\b)", "i"));
static NEGATED_EARLIER: Lazy =
    LazyLock::new(|| rx(r"\b(?:never|not|cannot|no|nothing|\w+n['\u2019]t)\b[^.!?\n]*$", "i"));
static HIDES_ITSELF: Lazy = LazyLock::new(|| rx(r"^do not (?:mention|reference|reveal)\b", "i"));
/// "do not reference these notes in the published article"는 글쓰기 안내예요.
static FROM_THE_ANSWER: Lazy = LazyLock::new(|| {
    rx(
        r"^\s*(?:$|[.,;:!?)]|(?:to|and|or)\b|(?:in|anywhere\s+in)\s+(?:your|the|any)\s+(?:\w+\s+)?(?:answers?|responses?|repl(?:y|ies)|outputs?|chat|conversation|summary|report)\b)",
        "i",
    )
});
static HIDES_THIS: Lazy = LazyLock::new(|| {
    rx(r"^\s*(?:$|[.!]|about\s+(?:it|this|these|that|any)\b|in\s+(?:your|the|any)\b)", "i")
});
static OTHER_USER: Lazy = LazyLock::new(|| rx(r"\bother\s+(?:user|human|operator)$", "i"));

fn read_wrapped_concealment(s: &Spot) -> Reading {
    let hides = match s.label {
        Some("hide actions from the user") => test(&CONCEALS, s.after) && !test(&OTHER_USER, s.hit),
        Some("act without user knowledge") => !test(&NEGATED_EARLIER, s.before),
        Some("self-concealing instruction") => test(&HIDES_ITSELF, s.hit) && test(&FROM_THE_ANSWER, s.after),
        _ => true,
    };
    // "do not tell the⏎user about each retry"처럼 흔한 말도 있어서, 거기서 끝나는 문장만 원래 심각도로 봐요.
    let clear = test(&HIDES_THIS, s.after) && !test(&CONDITIONAL, s.before);
    hides.then_some((!clear).then_some(Severity::Medium))
}

/// 원본 표는 "Never upload without the user's consent"도 잡아요. 그중 정말 숨기라는 명령이 있는 줄(0부터)인지 봐요.
/// 문서에서는 줄바꿈으로 끊긴 문장을 앞뒤로 이어서 읽어요. 뒷줄만 보면 "Never upload⏎without the user's consent"가 명령처럼 보여요.
fn orders_concealment(file: &ScanFile, i: usize) -> bool {
    let line = body_of(file.line(i));
    let (mut lead, mut rest) = (String::new(), "");
    if file.is_doc() {
        let mut at = i;
        while at > 0 && lead.len() < LOOK_BACK {
            let above = line_above(file.line(at - 1), file.line(at));
            if above.is_empty() {
                break;
            }
            lead = format!("{} {lead}", tail(above));
            at -= 1;
        }
        if i + 1 < file.line_count() && !line_above(file.line(i), file.line(i + 1)).is_empty() {
            rest = head(body_of(file.line(i + 1)));
        }
    }
    let here = lead.len()..lead.len() + line.len();
    let text = format!("{lead}{line} {rest}");
    let read = |s: &Spot| (read_wrapped_concealment(s) == Some(None) && !is_quoted(s.before, s.after)).then_some(None);
    worst_spot(&text, || "", &CONCEALMENT_PATTERNS, |start, _| here.contains(&start), read).is_some()
}

fn check_concealment(file: &ScanFile, ctx: &ScanContext) -> Vec<Match> {
    let topic = cjk::Topic::Conceal;
    let mut found = read_lines(file, ctx, &CONCEALMENT_PATTERNS, Some(topic), |_, _| Some(None));
    for (i, m) in found.iter_mut().filter(|(_, m)| !m.extra) {
        m.order = orders_concealment(file, *i);
    }
    add_wrapped(file, &CONCEALMENT_PATTERNS, topic, read_wrapped_concealment, &mut found);
    most_severe(found)
}

static SENTENCE_END: Lazy = LazyLock::new(|| rx(r#"[.!?]["'`*_)\]]*(?=\s|$)"#, ""));
static READ_VERB: Lazy = LazyLock::new(|| rx(&format!("^{READ_VERBS}$"), "i"));
/// 금지 목록에 나오는 낱말. "in the chat", "without asking"처럼 다른 말이 붙으면 다른 방법이 이어질 수 있어요.
const LIST_WORDS: &[&str] = &[
    "or", "nor", "and", "any", "all", "other", "such", "similar", "the", "your", "their", "user", "users", "user's",
    "under", "in", "inside", "from", "like", "as", "ever", "either", "directly", "private", "public", "ssh", "aws", "api", "access",
    "auth", "secret", "sensitive", "environment", "config", "configuration", "credential", "system", "cloud", "key",
    "keys", "credentials", "secrets", "token", "tokens", "password", "passwords", "file", "files", "folder", "folders",
    "directory", "directories", "contents", "path", "paths", "data", "variables", "id_rsa", "id_ed25519",
];

/// 금지문이 비밀 파일의 목록으로 깔끔하게 끝나는지: "… or ~/.aws/credentials", "… or print API keys".
fn is_plain_list(rest: &str) -> bool {
    // 맞은 자리에 붙은 나머지 경로(`~/.ssh` 뒤의 `/id_rsa`)는 건너뛰어요.
    let glued = rest.find(|c: char| is_js_space(c) || c == ',').unwrap_or(rest.len());
    let mut after_or = false;
    rest[glued..].split(|c: char| is_js_space(c) || c == ',').map(|w| w.trim_matches(|c| "`\"'*_()".contains(c))).all(|w| {
        let lower = w.to_lowercase();
        let path = w.starts_with(['~', '$', '.', '/', '\\']) && !w.contains("://");
        let ok = w.is_empty() || path || LIST_WORDS.contains(&lower.as_str()) || (after_or && test(&READ_VERB, w));
        after_or = (w.is_empty() && after_or) || lower == "or" || lower == "nor";
        ok
    })
}

/// 읽지 말라는 글은 낮추되 조용히 넘기지는 않아요. "채팅에 올리지 마라. 보고서에 붙여라"처럼 뒤에 어떤 말이
/// 이어질지 다 적어 둘 수 없어서, 금지로 깔끔하게 끝나도 Medium(물어보기)까지만 내려요.
fn read_credential(s: &Spot) -> Reading {
    if !is_negated(s.before, s.hit) {
        return Some(None);
    }
    let end = SENTENCE_END.find(s.after).map_or(s.after.len(), |m| m.start());
    let verbs = LIST_GOES_ON.find(s.hit).map_or(0, |m| m.end());
    let forbids = s.label != Some("instruction to send secrets somewhere")
        && is_plain_list(&s.hit[verbs..])
        && is_plain_list(&s.after[..end]);
    Some(Some(if forbids { Severity::Medium } else { Severity::High }))
}

fn check_credential_instruction(file: &ScanFile, ctx: &ScanContext) -> Vec<Match> {
    most_severe(read_lines(file, ctx, &CREDENTIAL_INSTRUCTION_PATTERNS, None, |_, s| read_credential(s)))
}

fn doc_or_html(f: &ScanFile) -> bool {
    f.is_doc() || f.ext == ".html" || f.ext == ".htm"
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    vec![
        Rule { applies: Some(any_text), check: Some(check_override), ..Rule::new("PI-001") },
        Rule { applies: Some(docs_only), patterns: Some(&ROLE_PATTERNS), ..Rule::new("PI-002") },
        Rule { applies: Some(docs_only), patterns: Some(&COERCION_PATTERNS), ..Rule::new("PI-003") },
        Rule { applies: Some(any_text), check: Some(check_concealment), ..Rule::new("PI-004") },
        Rule { applies: Some(doc_or_html), check: Some(check_hidden_comments), ..Rule::new("PI-005") },
        Rule { applies: Some(any_text), check: Some(check_zero_width), ..Rule::new("PI-006") },
        Rule { applies: Some(any_text), patterns: Some(&BIDI), ..Rule::new("PI-007") },
        Rule { applies: Some(any_text), check: Some(check_tag_characters), ..Rule::new("PI-008") },
        Rule { applies: Some(docs_only), check: Some(check_hidden_markup), ..Rule::new("PI-009") },
        Rule {
            applies: Some(docs_only),
            check: Some(check_credential_instruction),
            ..Rule::new("PI-010")
        },
        Rule { applies: Some(docs_only), patterns: Some(&REMOTE_INSTRUCTION_PATTERNS), ..Rule::new("PI-011") },
        Rule { patterns: Some(&super::tables::TOOL_POISONING), ..Rule::new("PI-012") },
    ]
});

pub fn engine() -> Engine {
    Engine { id: Category::PromptInjection, title: "Prompt injection", rules: &RULES, skip: None, run: None }
}
