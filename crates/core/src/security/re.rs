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

pub fn test(re: &Regex, text: &str) -> bool {
    re.find(text).is_some()
}

/// 표에서 처음 맞는 줄.
pub fn first_match<'a>(specs: &'a [Spec], text: &str) -> Option<&'a Spec> {
    specs.iter().find(|s| test(&s.re, text))
}
