//! 컨텍스트 고정비(추정): 에이전트가 세션을 시작할 때 항상 실어 두는 스킬 목록의 크기예요.
//!
//! 에이전트는 스킬 본문을 필요할 때만 읽지만, **name과 description은 모든 스킬 것을 매 세션 미리 실어요**
//! (그걸 보고 어떤 스킬을 쓸지 고르니까요). 그래서 스킬 하나의 고정비는 `name + description 전체`예요.
//!
//! # 추정식
//!
//! 실제 토크나이저를 쓰지 않아요 (모델마다 다르고, 이 앱은 100% 로컬·무의존이라서요).
//! 대신 글자 종류별 가중치로 **넉넉하게(보수적으로)** 어림해요:
//!
//! | 글자 | 토큰 |
//! |---|---|
//! | ASCII (영문·숫자·기호·공백) | 글자당 0.25 (= 4글자에 1토큰) |
//! | 그 밖의 비ASCII (악센트 라틴, 키릴, 기호 …) | 글자당 1 |
//! | CJK (한글·한자·가나·전각) | 글자당 1.5 |
//! | BMP 밖 (이모지 등) | 글자당 2 |
//!
//! `토큰 = 올림(가중치 합) + 항목당 4` — 4는 목록 한 줄의 모양(글머리, 구분자, 줄바꿈) 몫이에요.
//!
//! 이 값은 **추정치**예요. 결과에는 항상 `estimated: true`가 붙고, 화면에도 "추정"이라고 적어요.
//! 에이전트가 목록이 길 때 description을 잘라 싣는다면 실제 값은 이보다 작아요.

use serde::Serialize;

/// 가중치 단위: 1 = 0.25토큰. 정수로만 계산해서 플랫폼마다 결과가 같아요.
const Q_ASCII: u32 = 1;
const Q_OTHER: u32 = 4;
const Q_CJK: u32 = 6;
const Q_ASTRAL: u32 = 8;

/// 목록 한 줄의 모양(글머리·구분자·줄바꿈)에 드는 토큰.
pub const ENTRY_OVERHEAD_TOKENS: u32 = 4;
/// 압축 제안의 권장 길이(글자). "무엇을 하는지 한 문장 + 언제 쓰는지 한두 문장"이 들어가는 어림값이에요.
pub const RECOMMENDED_DESC_CHARS: usize = 400;
/// 화면·문서에 보여줄 추정식 한 줄.
pub const FORMULA: &str = "ceil(ascii*0.25 + other*1 + cjk*1.5 + astral*2) + 4 per skill";

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF      // 한글 자모
        | 0x2E80..=0x2FDF    // CJK 부수
        | 0x3000..=0x303F    // CJK 기호·문장부호
        | 0x3040..=0x30FF    // 히라가나·가타카나
        | 0x3100..=0x318F    // 주음부호·한글 호환 자모
        | 0x31A0..=0x31FF
        | 0x3200..=0x33FF    // 괄호 CJK·호환
        | 0x3400..=0x4DBF    // 한자 확장 A
        | 0x4E00..=0x9FFF    // 한자
        | 0xA000..=0xA4CF    // 이 문자
        | 0xA960..=0xA97F    // 한글 자모 확장 A
        | 0xAC00..=0xD7FF    // 한글 음절·자모 확장 B
        | 0xF900..=0xFAFF    // 한자 호환
        | 0xFF00..=0xFFEF    // 전각·반각
        | 0x20000..=0x3FFFF  // 한자 확장 B 이후
    )
}

fn quarters(c: char) -> u32 {
    if c.is_ascii() {
        Q_ASCII
    } else if is_cjk(c) {
        Q_CJK
    } else if (c as u32) >= 0x10000 {
        Q_ASTRAL
    } else {
        Q_OTHER
    }
}

/// 글 한 덩어리의 추정 토큰 수 (항목 오버헤드는 빼고).
pub fn estimate_tokens(text: &str) -> u32 {
    let q: u64 = text.chars().map(|c| quarters(c) as u64).sum();
    q.div_ceil(4).min(u32::MAX as u64) as u32
}

/// 스킬 하나가 세션마다 차지하는 고정비.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    /// name + description + 항목 오버헤드
    pub tokens: u32,
    pub name_tokens: u32,
    pub desc_tokens: u32,
    /// description 글자 수 (유니코드 스칼라 기준 — 검사 규칙의 1024자와 같은 세는 법)
    pub desc_chars: usize,
    /// 항상 true. 토크나이저가 아니라 추정식으로 낸 값이라는 표시예요.
    pub estimated: bool,
}

pub fn skill_cost(name: &str, description: &str) -> Cost {
    let name_tokens = estimate_tokens(name.trim());
    let desc_tokens = estimate_tokens(description.trim());
    Cost {
        tokens: name_tokens + desc_tokens + ENTRY_OVERHEAD_TOKENS,
        name_tokens,
        desc_tokens,
        desc_chars: description.trim().chars().count(),
        estimated: true,
    }
}

/// 비대한 description에 대한 압축 제안. **제안일 뿐이에요 — 파일은 절대 고치지 않아요.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// 권장 길이(글자)
    pub target_chars: usize,
    /// 초안의 추정 토큰
    pub draft_tokens: u32,
    /// 초안으로 바꾸면 줄어드는 추정 토큰
    pub saves_tokens: u32,
    /// 원문에서 뽑은 초안: 첫 문장(무엇을 하는지) + 트리거 문장(언제 쓰는지)
    pub draft: String,
    /// "언제 쓰는지"로 보이는 문장들 (핵심 트리거 요약)
    pub triggers: Vec<String>,
    pub estimated: bool,
}

/// "언제 쓰는지"를 말하는 문장에 흔히 나오는 표현. 소문자로 비교해요.
const TRIGGER_MARKERS: &[&str] = &[
    "use when", "use this", "use for", "use it", "used when", "when the user", "when you", "whenever", "trigger",
    "if the user", "asks", "asked",
    "할 때", "일 때", "때 써", "때 사용", "하면 써", "하면 사용", "부탁", "요청", "트리거", "달라고",
    "とき", "場合", "時に", "使用", "的时候", "的時候",
];

/// 문장으로 나눠요. 마침표류(`. ! ? 。 ！ ？`) 뒤에 공백이나 끝이 오면 문장 끝, 줄바꿈도 문장 끝이에요.
pub fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\n' || c == '\r' {
            push_sentence(&mut out, &mut cur);
            continue;
        }
        cur.push(c);
        let ends = match c {
            '。' | '！' | '？' => true,
            '.' | '!' | '?' => it.peek().is_none_or(|n| n.is_whitespace()),
            _ => false,
        };
        if ends {
            push_sentence(&mut out, &mut cur);
        }
    }
    push_sentence(&mut out, &mut cur);
    out
}

fn push_sentence(out: &mut Vec<String>, cur: &mut String) {
    let s = cur.trim();
    if !s.is_empty() {
        out.push(s.to_string());
    }
    cur.clear();
}

fn is_trigger(sentence: &str) -> bool {
    let low = sentence.to_lowercase();
    TRIGGER_MARKERS.iter().any(|m| low.contains(m))
}

/// 글자 수 기준으로 자르고 말줄임표를 붙여요. 가능하면 낱말 경계에서 잘라요.
fn clip(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let keep: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    let cut = match keep.rfind(char::is_whitespace) {
        Some(i) if i > keep.len() / 2 => &keep[..i],
        _ => keep.as_str(),
    };
    format!("{}…", cut.trim_end())
}

/// description이 `max_chars`를 넘으면 압축 제안을 만들어요. 넘지 않으면 `None`.
pub fn suggest(description: &str, max_chars: usize) -> Option<Suggestion> {
    let desc = description.trim();
    if desc.chars().count() <= max_chars {
        return None;
    }
    let target = RECOMMENDED_DESC_CHARS.min(max_chars).max(1);
    let all = sentences(desc);
    let lead = all.first().cloned().unwrap_or_default();
    let triggers: Vec<String> = all.iter().skip(1).filter(|s| is_trigger(s)).cloned().collect();

    let mut draft = clip(&lead, target);
    for t in &triggers {
        let next = draft.chars().count() + 1 + t.chars().count();
        if next > target {
            break;
        }
        draft.push(' ');
        draft.push_str(t);
    }
    let draft_tokens = estimate_tokens(&draft);
    Some(Suggestion {
        target_chars: target,
        draft_tokens,
        saves_tokens: estimate_tokens(desc).saturating_sub(draft_tokens),
        draft,
        triggers: triggers.into_iter().take(5).map(|t| clip(&t, 200)).collect(),
        estimated: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_is_about_four_chars_per_token() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2, "올림");
        assert_eq!(estimate_tokens(&"a".repeat(400)), 100);
    }

    #[test]
    fn non_ascii_weighs_more() {
        // 한글 음절 2자 = 3토큰 (1.5씩)
        assert_eq!(estimate_tokens("한글"), 3);
        assert_eq!(estimate_tokens("漢字かな"), 6);
        // 악센트 라틴·키릴은 1토큰씩
        assert_eq!(estimate_tokens("éй"), 2);
        // 이모지는 2토큰
        assert_eq!(estimate_tokens("🙂"), 2);
        // 같은 글자 수면 한글이 영어보다 무거워요.
        assert!(estimate_tokens("안녕하세요") > estimate_tokens("hello"));
        // 섞여도 가중치를 더한 뒤 한 번만 올려요: 4*0.25 + 2*1.5 = 4
        assert_eq!(estimate_tokens("pdf 한글"), 4);
    }

    #[test]
    fn skill_cost_adds_overhead_and_marks_estimated() {
        let c = skill_cost("pdf-tools", "Extract text from PDFs. Use when the user works with PDF files.");
        assert_eq!(c.name_tokens, 3);
        assert_eq!(c.desc_chars, 63);
        assert_eq!(c.desc_tokens, 16);
        assert_eq!(c.tokens, 3 + 16 + ENTRY_OVERHEAD_TOKENS);
        assert!(c.estimated);
        // 비어 있어도 목록 한 줄 몫은 있어요.
        assert_eq!(skill_cost("", "").tokens, ENTRY_OVERHEAD_TOKENS);
    }

    #[test]
    fn splits_sentences_in_several_scripts() {
        assert_eq!(sentences("One. Two! Three? v1.2 stays."), vec!["One.", "Two!", "Three?", "v1.2 stays."]);
        assert_eq!(sentences("첫 문장이에요. 둘째예요.\n셋째"), vec!["첫 문장이에요.", "둘째예요.", "셋째"]);
        assert_eq!(sentences("一つ目。二つ目。"), vec!["一つ目。", "二つ目。"]);
        assert!(sentences("  \n ").is_empty());
    }

    #[test]
    fn short_descriptions_get_no_suggestion() {
        assert!(suggest("Short and fine. Use when needed.", 1024).is_none());
        assert!(suggest(&"a".repeat(1024), 1024).is_none(), "기준과 같으면 후보가 아니에요");
    }

    #[test]
    fn long_description_keeps_lead_and_triggers() {
        let filler = "It also handles many unrelated details nobody needs to preload. ".repeat(20);
        let desc = format!(
            "Extracts text and tables from PDF files. {filler}Use when the user asks to read, merge or split a PDF. {filler}Trigger on .pdf attachments."
        );
        let s = suggest(&desc, 1024).expect("1024자를 넘어요");
        assert_eq!(s.target_chars, RECOMMENDED_DESC_CHARS);
        assert!(s.draft.starts_with("Extracts text and tables from PDF files."));
        assert!(s.draft.contains("Use when the user asks to read, merge or split a PDF."));
        assert!(s.draft.contains("Trigger on .pdf attachments."));
        assert!(!s.draft.contains("unrelated details"));
        assert!(s.draft.chars().count() <= s.target_chars);
        assert_eq!(s.triggers.len(), 2);
        assert!(s.saves_tokens > 0 && s.estimated);
        assert_eq!(s.saves_tokens, estimate_tokens(desc.trim()) - s.draft_tokens);
    }

    #[test]
    fn korean_triggers_and_overlong_lead() {
        let desc = format!("PDF를 다뤄요. {}사용자가 PDF를 합쳐 달라고 할 때 써요.", "이것저것 길게 늘어놓은 설명이에요. ".repeat(40));
        let s = suggest(&desc, 300).unwrap();
        assert_eq!(s.target_chars, 300);
        assert!(s.draft.contains("할 때 써요"));
        // 첫 문장 하나가 권장 길이보다 길면 잘라서 말줄임표를 붙여요.
        let one = "word ".repeat(400);
        let s = suggest(&one, 1024).unwrap();
        assert!(s.draft.ends_with('…'));
        assert!(s.draft.chars().count() <= RECOMMENDED_DESC_CHARS);
        assert!(s.triggers.is_empty());
    }

    #[test]
    fn threshold_is_configurable() {
        let desc = "a".repeat(250);
        assert!(suggest(&desc, 1024).is_none());
        let s = suggest(&desc, 200).unwrap();
        assert_eq!(s.target_chars, 200);
    }
}
