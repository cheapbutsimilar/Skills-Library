//! 룰과 결과 화면이 같이 쓰는 글자 도우미예요 (원본 `util/text.ts`, `util/distance.ts`).
//!
//! 원본은 UTF-16 단위로 길이를 세요. 여기서도 길이는 UTF-16 단위로 맞추되,
//! 자를 때는 글자(코드 포인트) 경계에서만 잘라요 — 이모지가 반으로 쪼개지지 않게요.

/// JS의 `\s` (공백 + 줄 끝). 눈에 안 보이는 U+FEFF도 들어 있어요.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn is_invisible(c: char) -> bool {
    matches!(c as u32,
        0x0000..=0x0008 | 0x000B | 0x000C | 0x000E..=0x001F | 0x007F..=0x009F | 0x00AD | 0x034F
        | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
        | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0
        | 0xE0000..=0xE0FFF)
}

/// 보이지 않는 글자·제어 문자를 `\u{XXXX}`로 드러내요.
pub fn visualize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if is_invisible(c) {
            out.push_str(&format!("\\u{{{:04X}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// UTF-16 단위로 `max`까지만 (글자 경계에서) 잘라요.
fn clip_utf16(s: &str, max: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > max {
            return &s[..i];
        }
    }
    s
}

/// 공백 묶음을 빈칸 하나로 (`replace(/\s+/g, ' ')`).
pub fn collapse_ws(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if is_js_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// 리포트에 넣을 안전한 한 줄 발췌 (공백 접기 → 자르기 → 숨은 글자 드러내기).
pub fn snippet(text: &str, max: usize) -> String {
    let collapsed = collapse_ws(text);
    let trimmed = collapsed.trim_matches(' ');
    if utf16_len(trimmed) > max {
        visualize(&format!("{}…", clip_utf16(trimmed, max)))
    } else {
        visualize(trimmed)
    }
}

/// UTF-16 단위 `[start, end)` 구간 (`line.slice(start, end)`). 글자 경계에 맞춰요.
pub fn utf16_slice(s: &str, start: usize, end: usize) -> &str {
    let mut units = 0;
    let mut from = s.len();
    let mut to = s.len();
    let mut found = false;
    for (i, c) in s.char_indices() {
        if !found && units >= start {
            from = i;
            found = true;
        }
        if units >= end {
            to = i;
            break;
        }
        units += c.len_utf16();
    }
    if from > to {
        return "";
    }
    &s[from..to]
}

pub const SNIPPET_MAX: usize = 180;

/// 기본 길이(180)로 자른 발췌.
pub fn snip(text: &str) -> String {
    snippet(text, SNIPPET_MAX)
}

/// 긴 줄에서도 걸린 부분이 보이도록, 맞은 위치를 가운데에 둔 발췌. 위치·길이는 바이트 단위예요.
pub fn snippet_around(line: &str, index: usize, match_len: usize) -> String {
    let max = SNIPPET_MAX;
    if utf16_len(line) <= max {
        return snippet(line, max);
    }
    let at = utf16_len(&line[..index.min(line.len())]);
    let len = utf16_len(&line[index.min(line.len())..(index + match_len).min(line.len())]);
    let start = at.saturating_sub((max - len.min(max)) / 2);
    let piece = utf16_slice(line, start, start + max);
    format!("{}{}", if start > 0 { "…" } else { "" }, snippet(piece, max))
}

/// 바이트 위치가 몇 번째 줄인지 (1부터).
pub fn line_of(content: &str, offset: usize) -> u32 {
    let end = offset.min(content.len());
    1 + content.as_bytes()[..end].iter().filter(|b| **b == b'\n').count() as u32
}

/// 글자 중 출력 가능한 것의 비율 (0..1). 원본처럼 UTF-16 단위로 세요.
pub fn printable_ratio(text: &str) -> f64 {
    let mut total = 0usize;
    let mut ok = 0usize;
    for c in text.chars() {
        let n = c.len_utf16();
        total += n;
        let u = c as u32;
        if (32..127).contains(&u) || u == 9 || u == 10 || u == 13 || u > 160 {
            ok += n;
        }
    }
    if total == 0 {
        0.0
    } else {
        ok as f64 / total as f64
    }
}

/// 바이트를 Latin-1 글자로 그대로 옮겨요 (`buf.toString('latin1')`).
pub fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

/// Damerau-Levenshtein (최적 문자열 정렬) 거리. 자리바꿈을 한 번으로 쳐서
/// "reqeusts" 같은 타이포스쿼팅을 잡아요. `max`를 넘으면 `max + 1`을 돌려줘요.
pub fn edit_distance(a: &str, b: &str, max: usize) -> usize {
    if a == b {
        return 0;
    }
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let cols = b.len() + 1;
    let mut prev2: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..cols).collect();
    for i in 1..=a.len() {
        let mut cur = vec![0usize; cols];
        cur[0] = i;
        let mut row_min = i;
        for j in 1..cols {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max {
            return max + 1;
        }
        prev2 = prev;
        prev = cur;
    }
    prev[cols - 1]
}
