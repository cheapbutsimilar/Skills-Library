//! `JSON.parse`와 같은 결과를 내는 작은 JSON 읽기 도구예요. package.json을 볼 때만 써요.
//!
//! `serde_json`을 쓰지 않는 이유가 둘 있어요.
//! - 키 순서: 원본은 `Object.entries` 순서(문서에 적힌 순서)대로 의존성·스크립트를 봐요.
//! - 관대함: npm(JS)은 짝 없는 서로게이트(`"\ud800"`) 같은 글도 읽어요. 우리만 못 읽으면
//!   그 틈으로 설치 훅을 숨길 수 있어서, JS가 읽는 것은 여기서도 읽어요.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number,
    Str(String),
    Array(Vec<Json>),
    /// 문서에 적힌 순서 그대로. 같은 키가 또 나오면 자리는 처음 것, 값은 마지막 것이에요.
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `Object.entries(value)`: 객체는 (키, 값), 배열은 (번호, 값).
    pub fn entries(&self) -> Vec<(String, &Json)> {
        match self {
            Json::Object(entries) => entries.iter().map(|(k, v)| (k.clone(), v)).collect(),
            Json::Array(items) => items.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
            _ => Vec::new(),
        }
    }
}

const MAX_DEPTH: usize = 512;

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

pub fn parse(text: &str) -> Option<Json> {
    let mut p = Parser { src: text.as_bytes(), pos: 0 };
    p.ws();
    let value = p.value(0)?;
    p.ws();
    (p.pos == p.src.len()).then_some(value)
}

impl Parser<'_> {
    fn ws(&mut self) {
        while matches!(self.src.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn eat(&mut self, lit: &[u8]) -> Option<()> {
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH {
            return None;
        }
        match *self.src.get(self.pos)? {
            b'n' => self.eat(b"null").map(|_| Json::Null),
            b't' => self.eat(b"true").map(|_| Json::Bool(true)),
            b'f' => self.eat(b"false").map(|_| Json::Bool(false)),
            b'"' => self.string().map(Json::Str),
            b'[' => self.array(depth),
            b'{' => self.object(depth),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while matches!(self.src.get(self.pos), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Option<Json> {
        if self.src.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        if self.src.get(self.pos) == Some(&b'0') {
            self.pos += 1;
        } else if self.digits() == 0 {
            return None;
        }
        if self.src.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return None;
            }
        }
        if matches!(self.src.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.src.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return None;
            }
        }
        Some(Json::Number)
    }

    fn hex4(&mut self) -> Option<u16> {
        let chunk = self.src.get(self.pos..self.pos + 4)?;
        let s = std::str::from_utf8(chunk).ok()?;
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.pos += 4;
        u16::from_str_radix(s, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        self.pos += 1; // 여는 따옴표
        let mut units: Vec<u16> = Vec::new();
        loop {
            let start = self.pos;
            while !matches!(self.src.get(self.pos)?, b'"' | b'\\' | 0..=0x1f) {
                self.pos += 1;
            }
            // 원문이 UTF-8 글자 경계에서만 끊기므로(구분자가 모두 ASCII) 그대로 붙여요.
            units.extend(std::str::from_utf8(&self.src[start..self.pos]).ok()?.encode_utf16());
            match self.src[self.pos] {
                b'"' => {
                    self.pos += 1;
                    // 짝 없는 서로게이트는 U+FFFD로 바꿔서 읽어요 (JS는 그대로 둬요).
                    return Some(String::from_utf16_lossy(&units));
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = *self.src.get(self.pos)?;
                    self.pos += 1;
                    let unit = match esc {
                        b'"' => b'"' as u16,
                        b'\\' => b'\\' as u16,
                        b'/' => b'/' as u16,
                        b'b' => 0x08,
                        b'f' => 0x0c,
                        b'n' => b'\n' as u16,
                        b'r' => b'\r' as u16,
                        b't' => b'\t' as u16,
                        b'u' => self.hex4()?,
                        _ => return None,
                    };
                    units.push(unit);
                }
                _ => return None, // 문자열 안의 제어 문자
            }
        }
    }

    fn array(&mut self, depth: usize) -> Option<Json> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.src.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(Json::Array(items));
        }
        loop {
            self.ws();
            items.push(self.value(depth + 1)?);
            self.ws();
            match *self.src.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn object(&mut self, depth: usize) -> Option<Json> {
        self.pos += 1;
        let mut entries: Vec<(String, Json)> = Vec::new();
        // 키가 수만 개여도 겹치는 키를 바로 찾게 자리를 적어 둬요.
        let mut places: HashMap<String, usize> = HashMap::new();
        self.ws();
        if self.src.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(Json::Object(entries));
        }
        loop {
            self.ws();
            if self.src.get(self.pos) != Some(&b'"') {
                return None;
            }
            let key = self.string()?;
            self.ws();
            self.eat(b":")?;
            self.ws();
            let value = self.value(depth + 1)?;
            match places.get(&key) {
                Some(at) => entries[*at].1 = value,
                None => {
                    places.insert(key.clone(), entries.len());
                    entries.push((key, value));
                }
            }
            self.ws();
            match *self.src.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_document_order_and_last_duplicate() {
        let v = parse(r#"{"b": 1, "a": "x", "b": "y"}"#).unwrap();
        assert_eq!(
            v,
            Json::Object(vec![("b".into(), Json::Str("y".into())), ("a".into(), Json::Str("x".into()))])
        );
    }

    #[test]
    fn reads_what_json_parse_reads() {
        assert_eq!(parse(r#""a\u0041\n\ud83d\ude00""#), Some(Json::Str("aA\n😀".into())));
        // 짝 없는 서로게이트: serde_json은 거부하지만 JS는 읽어요.
        assert!(parse(r#"{"scripts": {"postinstall": "x \ud800"}}"#).is_some());
        assert_eq!(parse(" [1, -2.5e+3, true, null] ").map(|v| v.entries().len()), Some(4));
    }

    #[test]
    fn rejects_what_json_parse_rejects() {
        for bad in ["", "{", "{'a': 1}", "[1,]", "{\"a\":1,}", "01", "1.", "\"a\nb\"", "nul", "[] x", "// c\n{}"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
