//! 정규식 도우미예요. 원본(mcp-firewall)이 JS 정규식이라 ECMAScript 호환 엔진 `regress`로 읽어요.
//! 덕분에 전방·후방 탐색, 이름 붙은 그룹, `\p{…}`, ASCII 기준 `\b` `\w` 같은 JS 의미가 그대로예요.

use super::Severity;
use regress::Regex;
use std::sync::LazyLock;

/// 표에 적는 원본 한 줄 (패턴·플래그·라벨·심각도).
pub struct Src {
    pub re: &'static str,
    pub flags: &'static str,
    pub label: &'static str,
    pub severity: Option<Severity>,
}

/// 컴파일한 패턴 한 줄. 원본의 `PatternSpec`이에요.
pub struct Spec {
    pub re: Regex,
    pub label: Option<&'static str>,
    pub severity: Option<Severity>,
}

pub type Table = LazyLock<Vec<Spec>>;
pub type Lazy = LazyLock<Regex>;

/// 패턴은 모두 소스에 적힌 상수라서, 틀리면 테스트(`every_pattern_compiles`)에서 바로 드러나요.
pub fn rx(pattern: &str, flags: &str) -> Regex {
    match Regex::with_flags(pattern, flags) {
        Ok(re) => re,
        Err(e) => panic!("bad security pattern /{pattern}/{flags}: {e}"),
    }
}

pub fn compile(src: &[Src]) -> Vec<Spec> {
    src.iter()
        .map(|s| Spec {
            re: rx(s.re, s.flags),
            label: (!s.label.is_empty()).then_some(s.label),
            severity: s.severity,
        })
        .collect()
}

/// `m` 플래그와 함께 쓰는 `^\s*`예요. 그대로 쓰면 빈 줄이 이어진 곳에서 줄마다 끝까지 다시 훑어서 시간이 제곱으로 늘어요.
/// 앞쪽 빈 줄은 200자까지만 보고, 그보다 긴 들여쓰기는 그 줄 안에서만 봐서 놓치는 글은 없어요.
pub const LINE_LEAD: &str = r"^(?:\s{0,200}|[^\S\r\n\u2028\u2029]*)";

/// 마지막 `close`까지의 글. 닫는 표시가 없는 꼬리에서는 여는 표시마다 파일 끝까지 훑게 돼서 미리 잘라요.
/// `extra`는 닫는 표시 뒤로 패턴이 더 읽는 글자 수예요.
pub fn up_to_last<'a>(text: &'a str, close: &str, extra: usize) -> &'a str {
    let Some(at) = text.rfind(close) else { return "" };
    let end = at + close.len();
    let more = text[end..].char_indices().nth(extra).map_or(text.len(), |(i, _)| end + i);
    &text[..more]
}

pub fn test(re: &Regex, text: &str) -> bool {
    re.find(text).is_some()
}

/// 표에서 처음 맞는 줄.
pub fn first_match<'a>(specs: &'a [Spec], text: &str) -> Option<&'a Spec> {
    specs.iter().find(|s| test(&s.re, text))
}
