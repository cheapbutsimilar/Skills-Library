//! 한도를 둔 재귀 디코더예요 (원본 `engines/decode.ts`).
//! 인코딩된 덩어리(base64, hex, `\x`·`\u` 이스케이프, 문자 코드 배열, gzip)를 찾아
//! 메모리에서 풀고 다시 검사해요. 푼 내용은 데이터로만 들여다봐요.

use super::re::{first_match, rx, test, Lazy};
use super::tables::PAYLOAD_INDICATORS;
use super::text::printable_ratio;
use flate2::read::{GzDecoder, ZlibDecoder};
use std::io::Read;
use std::sync::LazyLock;

pub const MAX_DECODE_DEPTH: usize = 3;
const MAX_CANDIDATES_PER_TEXT: usize = 200;
const MAX_CANDIDATE_CHARS: usize = 400_000;
const MAX_INFLATED_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Base64,
    Hex,
    HexEscape,
    UnicodeEscape,
    Charcodes,
    Gzip,
    Url,
}

impl Encoding {
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Base64 => "base64",
            Encoding::Hex => "hex",
            Encoding::HexEscape => "hex-escape",
            Encoding::UnicodeEscape => "unicode-escape",
            Encoding::Charcodes => "charcodes",
            Encoding::Gzip => "gzip",
            Encoding::Url => "url-encoding",
        }
    }
}

pub fn chain_text(chain: &[Encoding]) -> String {
    chain.iter().map(|e| e.name()).collect::<Vec<_>>().join(" → ")
}

pub struct Candidate {
    pub encoding: Encoding,
    /// 글 안에서의 바이트 위치.
    pub index: usize,
    pub raw: String,
    pub bytes: Vec<u8>,
}

static B64: Lazy =
    LazyLock::new(|| rx(r"(?<![A-Za-z0-9+/_-])[A-Za-z0-9+/_-]{20,}={0,2}(?![A-Za-z0-9+/_-])", ""));
static HEX: Lazy = LazyLock::new(|| rx(r"(?<![0-9a-zA-Z])(?:0x)?((?:[0-9a-fA-F]{2}){16,})(?![0-9a-zA-Z])", ""));
static HEX_ESCAPE: Lazy = LazyLock::new(|| rx(r"(?:\\x[0-9a-fA-F]{2}){6,}", ""));
static UNICODE_ESCAPE: Lazy =
    LazyLock::new(|| rx(r"(?:\\u[0-9a-fA-F]{4}|\\u\{[0-9a-fA-F]{1,6}\}){6,}", ""));
static UNICODE_UNIT: Lazy = LazyLock::new(|| rx(r"\\u\{([0-9a-fA-F]+)\}|\\u([0-9a-fA-F]{4})", ""));
static CHARCODES: Lazy = LazyLock::new(|| {
    rx(
        r"(?:\[|\()\s*((?:(?:0x[0-9a-fA-F]{1,2}|\d{1,3})\s*,\s*){7,}(?:0x[0-9a-fA-F]{1,2}|\d{1,3}))\s*(?:\]|\))",
        "",
    )
});
static URL_ENCODED: Lazy = LazyLock::new(|| rx(r"(?:%[0-9a-fA-F]{2}){8,}", ""));
static HIDDEN_URL: Lazy = LazyLock::new(|| rx(r#"^\s*(https?|wss?|ftp):\/\/[^\s"'<>]+\s*$"#, ""));
static SCHEMA_URL: Lazy = LazyLock::new(|| rx(r"w3\.org|schema\.org|json-schema\.org", ""));

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 16진수 글자를 두 개씩 바이트로. 짝이 안 맞거나 다른 글자가 나오면 거기서 멈춰요.
fn from_hex(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len() / 2);
    for pair in b.chunks_exact(2) {
        match (hex_val(pair[0]), hex_val(pair[1])) {
            (Some(h), Some(l)) => out.push(h << 4 | l),
            _ => break,
        }
    }
    out
}

fn b64_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a') as u32 + 26),
        b'0'..=b'9' => Some((b - b'0') as u32 + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

fn decode_base64(raw: &str) -> Option<Vec<u8>> {
    let normal = raw.trim_end_matches('=');
    if normal.len() % 4 == 1 {
        return None;
    }
    // 순수 16진수는 base64보다 식별자일 가능성이 훨씬 커요.
    if normal.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(normal.len() * 3 / 4);
    for chunk in normal.as_bytes().chunks(4) {
        let mut acc = 0u32;
        for (i, b) in chunk.iter().enumerate() {
            acc |= b64_val(*b)? << (18 - 6 * i as u32);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    (out.len() >= 12).then_some(out)
}

/// `\uXXXX` · `\u{X}` 줄을 글자로 풀어 UTF-8 바이트로 돌려줘요 (짝이 맞는 서로게이트는 합쳐요).
fn decode_unicode_escapes(raw: &str) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    for m in UNICODE_UNIT.find_iter(raw) {
        let hex = m.group(1).or_else(|| m.group(2)).map(|r| &raw[r]).unwrap_or("0");
        let cp = u32::from_str_radix(hex, 16).unwrap_or(u32::MAX);
        if cp <= 0xFFFF {
            units.push(cp as u16);
        } else if cp <= 0x10FFFF {
            let v = cp - 0x10000;
            units.push(0xD800 + (v >> 10) as u16);
            units.push(0xDC00 + (v & 0x3FF) as u16);
        }
    }
    String::from_utf16_lossy(&units).into_bytes()
}

/// JS의 `Number("0x1f")` / `Number("065")` 중 여기서 나올 수 있는 꼴만.
fn parse_code(s: &str) -> Option<u32> {
    let s = s.trim();
    match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

/// 글에서 인코딩된 것처럼 보이는 덩어리를 모두 찾아요.
pub fn find_candidates(text: &str) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    let mut push = |encoding: Encoding, index: usize, raw: &str, bytes: Option<Vec<u8>>| {
        if let Some(bytes) = bytes {
            if !bytes.is_empty() && raw.len() <= MAX_CANDIDATE_CHARS && out.len() < MAX_CANDIDATES_PER_TEXT {
                out.push(Candidate { encoding, index, raw: raw.to_string(), bytes });
            }
        }
    };
    for m in B64.find_iter(text) {
        let raw = &text[m.range()];
        push(Encoding::Base64, m.start(), raw, decode_base64(raw));
    }
    for m in HEX.find_iter(text) {
        let digits = m.group(1).map(|r| &text[r]).unwrap_or("");
        push(Encoding::Hex, m.start(), &text[m.range()], Some(from_hex(digits)));
    }
    for m in HEX_ESCAPE.find_iter(text) {
        let raw = &text[m.range()];
        push(Encoding::HexEscape, m.start(), raw, Some(from_hex(&raw.replace("\\x", ""))));
    }
    for m in UNICODE_ESCAPE.find_iter(text) {
        let raw = &text[m.range()];
        push(Encoding::UnicodeEscape, m.start(), raw, Some(decode_unicode_escapes(raw)));
    }
    for m in CHARCODES.find_iter(text) {
        let list = m.group(1).map(|r| &text[r]).unwrap_or("");
        let nums: Option<Vec<u8>> = list
            .split(',')
            .map(|n| parse_code(n).filter(|v| (9..=126).contains(v)).map(|v| v as u8))
            .collect();
        push(Encoding::Charcodes, m.start(), &text[m.range()], nums);
    }
    for m in URL_ENCODED.find_iter(text) {
        let raw = &text[m.range()];
        push(Encoding::Url, m.start(), raw, Some(from_hex(&raw.replace('%', ""))));
    }
    out.sort_by_key(|c| c.index);
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// 매직 넘버로 네이티브 실행 파일을 알아봐요.
pub fn executable_magic(b: &[u8]) -> Option<&'static str> {
    if b.len() > 4 && b[..4] == [0x7f, 0x45, 0x4c, 0x46] {
        return Some("ELF executable");
    }
    if b.len() > 64 && b[0] == 0x4d && b[1] == 0x5a {
        let lfanew = u32::from_le_bytes([b[60], b[61], b[62], b[63]]) as usize;
        if contains(b, b"This program") || lfanew < b.len() {
            return Some("Windows PE executable");
        }
    }
    if b.len() > 4 {
        let magic = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        if [0xfeedface, 0xfeedfacf, 0xcefaedfe, 0xcffaedfe, 0xcafebabe].contains(&magic) {
            return Some("Mach-O executable");
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    SuspiciousText,
    Executable,
    HiddenUrl,
}

#[derive(Clone, Debug)]
pub struct DecodeHit {
    /// 원문에서 가장 바깥 덩어리의 바이트 위치.
    pub index: usize,
    pub raw: String,
    /// 벗겨 낸 인코딩 (바깥부터).
    pub chain: Vec<Encoding>,
    pub kind: HitKind,
    pub indicator: String,
    /// 풀어낸 글 (실행 파일이면 빈 문자열).
    pub decoded: String,
}

fn read_capped<R: Read>(reader: R) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    // 올바르지 않거나 너무 크면 불투명한 것으로 봐요.
    reader.take(MAX_INFLATED_BYTES + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MAX_INFLATED_BYTES).then_some(out)
}

fn inflate(bytes: &[u8]) -> Option<Vec<u8>> {
    match bytes {
        [0x1f, 0x8b, ..] => read_capped(GzDecoder::new(bytes)),
        [0x78, 0x01 | 0x5e | 0x9c | 0xda, ..] => read_capped(ZlibDecoder::new(bytes)),
        _ => None,
    }
}

struct Inspected {
    chain: Vec<Encoding>,
    kind: HitKind,
    indicator: String,
    decoded: String,
}

fn inspect(bytes: &[u8], chain: Vec<Encoding>, depth: usize, max_depth: usize) -> Option<Inspected> {
    if let Some(magic) = executable_magic(bytes) {
        return Some(Inspected {
            chain,
            kind: HitKind::Executable,
            indicator: magic.to_string(),
            decoded: String::new(),
        });
    }
    if let Some(inflated) = inflate(bytes) {
        let mut next = chain;
        next.push(Encoding::Gzip);
        return inspect(&inflated, next, depth, max_depth);
    }
    let text = std::str::from_utf8(bytes).ok()?;
    if text.contains('\u{FFFD}') || printable_ratio(text) < 0.92 {
        return None;
    }
    if let Some(hit) = first_match(&PAYLOAD_INDICATORS, text) {
        return Some(Inspected {
            chain,
            kind: HitKind::SuspiciousText,
            indicator: hit.label.unwrap_or("suspicious content").to_string(),
            decoded: text.to_string(),
        });
    }
    if depth < max_depth {
        for inner in find_candidates(text) {
            let mut next = chain.clone();
            next.push(inner.encoding);
            if let Some(nested) = inspect(&inner.bytes, next, depth + 1, max_depth) {
                return Some(nested);
            }
        }
    }
    if test(&HIDDEN_URL, text) && !test(&SCHEMA_URL, text) {
        return Some(Inspected {
            chain,
            kind: HitKind::HiddenUrl,
            indicator: "encoded URL".to_string(),
            decoded: text.to_string(),
        });
    }
    None
}

/// 풀어서 다시 검사해요. `text` 안의 덩어리 중, (최대 `max_depth`겹까지) 풀어낸 모습이
/// 수상한 것을 모두 돌려줘요.
pub fn decode_and_rescan(text: &str, max_depth: usize) -> Vec<DecodeHit> {
    let mut hits = Vec::new();
    for cand in find_candidates(text) {
        if let Some(res) = inspect(&cand.bytes, vec![cand.encoding], 1, max_depth) {
            hits.push(DecodeHit {
                index: cand.index,
                raw: cand.raw,
                chain: res.chain,
                kind: res.kind,
                indicator: res.indicator,
                decoded: res.decoded,
            });
        }
    }
    hits
}

/// "평범한 ASCII를 왜 이스케이프로 썼지?" 판단용.
pub fn is_mostly_ascii(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let ascii = bytes.iter().filter(|b| (0x20..0x7f).contains(*b)).count();
    ascii as f64 / bytes.len() as f64 > 0.95
}
