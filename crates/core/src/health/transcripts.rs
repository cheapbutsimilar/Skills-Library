//! 로컬 에이전트 트랜스크립트에서 "스킬이 실제로 발동한 기록"을 읽어요.
//!
//! **읽기만 해요.** 로그를 고치거나 어디로 보내지 않아요 (이 앱은 100% 로컬이에요).
//! 에이전트마다 로그 모양이 달라서 [`TranscriptAdapter`]로 나눴어요. 지금은 Claude Code만 있고,
//! Codex·Gemini는 같은 trait을 구현해서 [`adapters`]에 더하면 돼요.
//!
//! # Claude Code 로그 형식 — 확인한 근거
//!
//! Claude Code는 세션마다 `~/.claude/projects/<프로젝트>/<세션 id>.jsonl`에 한 줄에 JSON 하나씩 적어요
//! (하위 에이전트는 `<세션 id>/subagents/*.jsonl`). 아래 모양은 **Claude Code 2.1.336이 실제로 남긴
//! 로그에서 직접 확인**했어요 (2026-12, Linux):
//!
//! ```json
//! {"type":"assistant","timestamp":"2026-12-04T08:41:42.492Z","isSidechain":false,"sessionId":"…","uuid":"…",
//!  "message":{"role":"assistant","content":[
//!    {"type":"tool_use","id":"toolu_01Cp…","name":"Skill","input":{"skill":"run"}}]}}
//! ```
//!
//! - 스킬 발동 = `type: "assistant"` 레코드의 `message.content[]` 안 `tool_use` 블록 중 `name == "Skill"`.
//!   스킬 이름은 `input.skill`이에요. 이 이름은 SKILL.md의 `name`이 아니라 **설치 폴더 이름**이었어요
//!   (`~/.claude/skills/session-start-hook/`의 `name: startup-hook-skill`이 `session-start-hook`으로 불렸어요).
//!   그래서 집계할 때 폴더 이름과 `name` 둘 다로 찾아요.
//! - 시각은 최상위 `timestamp` (RFC 3339, UTC).
//! - 뒤따르는 `type: "user"` 레코드(`toolUseResult.commandName`, `"Launching skill: …"`)는 같은 발동의
//!   결과라서 세지 않아요.
//! - 같은 `tool_use` 블록이 여러 파일에 다시 적힐 수 있어서(세션 이어하기) `id`로 한 번만 세요.
//! - 도구 결과 안에 `"name":"Skill"` 같은 글자가 **문자열로** 들어 있을 수 있어요(로그를 출력한 경우 등).
//!   그래서 글자 찾기가 아니라 JSON 구조로만 판단해요.
//!
//! 직접 확인하지 못해서 **공개된 형식에 기대는 부분**:
//!
//! - 사용자가 `/스킬이름`을 직접 친 경우: 사용자 메시지 글에 `<command-name>/이름</command-name>`이 들어가는
//!   것으로 알려져 있어요. 이 환경의 로그에는 그런 레코드가 없어서 fixture로만 테스트했어요.
//!   글이 명령 태그(`<command-message>` 또는 `<command-name>`)로 **시작할 때만** 받아요 — 실제 로그에서
//!   대화 요약 레코드(`isCompactSummary: true`)가 이 태그를 글 중간에 인용하고 있었고, 그건 발동이 아니에요.
//!   (형식이 다르면 그냥 안 세질 뿐이에요. 기본 명령 `/clear` 같은 것도 같은 태그를 쓰지만,
//!   라이브러리 스킬 이름과 같을 때만 집계에 잡혀요.)
//! - `input.skill` 대신 `input.command`·`input.name`을 쓰던 예전 버전이 있었다고 해서 그것도 받아요.
//! - 플러그인 스킬은 `플러그인:스킬` 이름으로 불려요(`anthropic-skills:pdf` 등 — 이 환경의 스킬 목록에서 확인).
//!   이 앱이 설치하는 폴더 스킬과 다른 것이라 이름이 정확히 같을 때만 세요.
//! - 로그 위치는 `CLAUDE_CONFIG_DIR`로 바꿀 수 있고, `~/.config/claude`를 쓰는 경우도 있다고 해서 후보로 같이 봐요.
//!
//! Claude Code는 기본으로 오래된 로그를 지워요(`cleanupPeriodDays`, 기본 30일). 그래서 "최근 90일"은
//! 남아 있는 로그 범위 안에서만 맞아요 — [`Usage::earliest`]로 로그가 어디까지 남아 있는지 같이 알려줘요.

use crate::fsutil;
use crate::targets::Agent;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub const DAY_MS: u64 = 86_400_000;
/// 이보다 긴 줄은 읽지 않아요. 스킬 호출 레코드는 작고, 긴 줄은 도구 결과(파일 내용·이미지)예요.
pub const MAX_LINE_BYTES: usize = 1024 * 1024;
/// 한 번에 훑는 로그 파일 수 상한.
pub const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 6;
/// 로그가 언제부터 남아 있는지 알려고 파일 앞에서 읽어 보는 줄 수.
const HEAD_LINES: usize = 40;

/// 스킬 발동 한 번.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// 로그에 적힌 스킬 이름 (다듬은 것: 앞의 `/` 제거, 소문자)
    pub skill: String,
    /// 발동 시각 (epoch ms)
    pub at: u64,
    /// 중복 제거 키 (`tool_use` id 등)
    pub id: String,
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// 에이전트가 Skill 도구로 불렀어요.
    Tool,
    /// 사용자가 `/이름`으로 직접 불렀어요.
    Slash,
}

/// 줄 하나를 읽은 결과.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub invocations: Vec<Invocation>,
    /// 읽으려 했는데 깨진 줄이에요 (건너뛰어요).
    pub bad: bool,
}

/// 에이전트별 로그 읽는 법. 새 에이전트는 이걸 구현해서 [`adapters`]에 더해요.
pub trait TranscriptAdapter: Sync {
    /// `claude-code` 같은 짧은 이름 (리포트에 "어디서 읽었는지"로 보여줘요)
    fn id(&self) -> &'static str;
    /// 이 로그가 발동을 기록하는 에이전트. 그 에이전트의 설치 위치에 있는 스킬만 "측정된다"고 봐요.
    fn agent(&self) -> Agent;
    /// 로그가 있을 만한 폴더들 (없어도 돼요).
    fn roots(&self, env: &LogEnv) -> Vec<PathBuf>;
    /// 이 파일이 트랜스크립트인지.
    fn is_transcript(&self, path: &Path) -> bool;
    /// 줄 하나에서 스킬 발동을 찾아요. 관계없는 줄은 빈 결과를 돌려줘요. **절대 패닉하면 안 돼요.**
    fn parse_line(&self, line: &[u8]) -> Line;
    /// 줄 하나의 기록 시각 (로그가 언제부터 남아 있는지 알려고 써요).
    fn record_time(&self, line: &[u8]) -> Option<u64>;
}

/// 로그 위치를 정하는 환경. 테스트에서는 직접 채워요.
#[derive(Debug, Clone, Default)]
pub struct LogEnv {
    pub home: PathBuf,
    /// `CLAUDE_CONFIG_DIR`
    pub claude_config_dir: Option<PathBuf>,
    /// `XDG_CONFIG_HOME`
    pub xdg_config_home: Option<PathBuf>,
}

impl LogEnv {
    /// `home`이 비어 있으면 환경 변수에서 찾아요 ([`home_from_env`]).
    pub fn from_os(home: PathBuf) -> Self {
        let var = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty());
        let home = if home.as_os_str().is_empty() { home_from_env(|k| std::env::var_os(k).map(PathBuf::from)).unwrap_or_default() } else { home };
        LogEnv { home, claude_config_dir: var("CLAUDE_CONFIG_DIR"), xdg_config_home: var("XDG_CONFIG_HOME") }
    }
}

/// OS별 홈 폴더: `HOME`(macOS·Linux) → `USERPROFILE`(Windows) → `HOMEDRIVE`+`HOMEPATH`(예전 Windows).
pub fn home_from_env(get: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let ok = |p: PathBuf| (!p.as_os_str().is_empty()).then_some(p);
    if let Some(h) = get("HOME").and_then(ok) {
        return Some(h);
    }
    if let Some(h) = get("USERPROFILE").and_then(ok) {
        return Some(h);
    }
    match (get("HOMEDRIVE").and_then(ok), get("HOMEPATH").and_then(ok)) {
        (Some(d), Some(p)) => {
            let mut s = d.into_os_string();
            s.push(p.as_os_str());
            Some(PathBuf::from(s))
        }
        _ => None,
    }
}

/// 지금 지원하는 어댑터들. Codex·Gemini 어댑터를 만들면 여기에 더해요.
pub fn adapters() -> Vec<&'static dyn TranscriptAdapter> {
    vec![&ClaudeCode]
}

// ───────────────────────── Claude Code ─────────────────────────

pub struct ClaudeCode;

const SKILL_TOOL: &str = "Skill";
const CMD_OPEN: &str = "<command-name>";
const CMD_CLOSE: &str = "</command-name>";
const CMD_MESSAGE_OPEN: &str = "<command-message>";

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.len() >= needle.len() && hay.windows(needle.len()).any(|w| w == needle)
}

/// 로그에 적힌 이름을 비교하기 좋게 다듬어요: 공백·앞의 `/` 제거, 소문자.
pub fn normalize_name(name: &str) -> String {
    name.trim().trim_start_matches('/').trim().to_lowercase()
}

/// 사용자 메시지 글이 슬래시 명령 레코드면 그 이름을 돌려줘요.
///
/// 글이 **명령 태그로 시작할 때만** 받아요. 글 중간에 `<command-name>`이 들어 있는 것은 명령이 아니라
/// 그 태그를 인용한 글이에요 — 실제 로그에서 대화 요약 레코드가 이 태그를 인용한 걸 발동으로 잘못 센 적이 있어요.
fn slash_name(text: &str) -> Option<String> {
    let text = text.trim_start();
    if !text.starts_with(CMD_OPEN) && !text.starts_with(CMD_MESSAGE_OPEN) {
        return None;
    }
    let after = &text[text.find(CMD_OPEN)? + CMD_OPEN.len()..];
    let name = normalize_name(&after[..after.find(CMD_CLOSE)?]);
    // 이름처럼 생긴 것만 받아요.
    (!name.is_empty() && name.len() <= 128 && !name.contains(char::is_whitespace)).then_some(name)
}

impl TranscriptAdapter for ClaudeCode {
    fn id(&self) -> &'static str {
        "claude-code"
    }

    fn agent(&self) -> Agent {
        Agent::ClaudeCode
    }

    fn roots(&self, env: &LogEnv) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        let mut add = |p: PathBuf| {
            if !p.as_os_str().is_empty() && !out.contains(&p) {
                out.push(p);
            }
        };
        if let Some(c) = &env.claude_config_dir {
            add(c.join("projects"));
        }
        if !env.home.as_os_str().is_empty() {
            add(env.home.join(".claude").join("projects"));
            let xdg = env.xdg_config_home.clone().unwrap_or_else(|| env.home.join(".config"));
            add(xdg.join("claude").join("projects"));
        }
        out
    }

    fn is_transcript(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
    }

    fn parse_line(&self, line: &[u8]) -> Line {
        // 싸게 거르기: 스킬 호출일 수 있는 줄만 JSON으로 읽어요.
        let tool = contains(line, b"\"Skill\"");
        let slash = contains(line, CMD_OPEN.as_bytes());
        if !tool && !slash {
            return Line::default();
        }
        if line.len() > MAX_LINE_BYTES {
            return Line::default();
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            return Line { invocations: Vec::new(), bad: true };
        };
        let Some(at) = v.get("timestamp").and_then(Value::as_str).and_then(parse_rfc3339_ms) else {
            return Line::default();
        };
        let uuid = v.get("uuid").and_then(Value::as_str).unwrap_or("");
        let content = v.get("message").and_then(|m| m.get("content"));
        let mut out = Vec::new();
        match v.get("type").and_then(Value::as_str) {
            Some("assistant") => {
                for (i, b) in content.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or_default().iter().enumerate() {
                    if b.get("type").and_then(Value::as_str) != Some("tool_use") || b.get("name").and_then(Value::as_str) != Some(SKILL_TOOL) {
                        continue;
                    }
                    let input = b.get("input");
                    let name = ["skill", "command", "name"]
                        .iter()
                        .find_map(|k| input.and_then(|x| x.get(k)).and_then(Value::as_str))
                        .map(normalize_name)
                        .unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    let id = match b.get("id").and_then(Value::as_str) {
                        Some(id) if !id.is_empty() => id.to_string(),
                        _ => format!("{uuid}#{i}"),
                    };
                    out.push(Invocation { skill: name, at, id, source: Source::Tool });
                }
            }
            // 스킬 본문을 실어 주는 레코드(isMeta)와 대화 요약 레코드(isCompactSummary)는 발동이 아니에요.
            Some("user") if slash && !flag(&v, "isMeta") && !flag(&v, "isCompactSummary") => {
                let name = match content {
                    Some(Value::String(s)) => slash_name(s),
                    Some(Value::Array(blocks)) => blocks
                        .iter()
                        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                        .find_map(|b| b.get("text").and_then(Value::as_str).and_then(slash_name)),
                    _ => None,
                };
                if let Some(name) = name {
                    out.push(Invocation { skill: name, at, id: format!("{uuid}/slash#0"), source: Source::Slash });
                }
            }
            _ => {}
        }
        Line { invocations: out, bad: false }
    }

    fn record_time(&self, line: &[u8]) -> Option<u64> {
        if line.len() > MAX_LINE_BYTES || !contains(line, b"\"timestamp\"") {
            return None;
        }
        let v: Value = serde_json::from_slice(line).ok()?;
        v.get("timestamp").and_then(Value::as_str).and_then(parse_rfc3339_ms)
    }
}

// ───────────────────────── 시각 ─────────────────────────

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2026-12-04T08:41:42.492Z`, `…+09:00` 같은 RFC 3339 시각을 epoch ms로 바꿔요. 이상하면 `None`.
pub fn parse_rfc3339_ms(s: &str) -> Option<u64> {
    let b = s.trim().as_bytes();
    if b.len() < 20 || !b.is_ascii() {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> {
        let part = b.get(from..to)?;
        if part.is_empty() || !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    if b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (y, mo, d, h, mi, sec) = (num(0, 4)?, num(5, 7)?, num(8, 10)?, num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let mut i = 19;
    let mut ms = 0i64;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        // 밀리초까지만 써요 (자리가 모자라면 0으로 채워요).
        let mut digits = [b'0'; 3];
        for (k, c) in b[start..i].iter().take(3).enumerate() {
            digits[k] = *c;
        }
        ms = std::str::from_utf8(&digits).ok()?.parse().ok()?;
    }
    let offset_min = match b.get(i)? {
        b'Z' | b'z' if i + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if i + 6 == b.len() && b[i + 3] == b':' => {
            let (oh, om) = (num(i + 1, i + 3)?, num(i + 4, i + 6)?);
            if oh > 23 || om > 59 {
                return None;
            }
            let m = oh * 60 + om;
            if *sign == b'+' {
                m
            } else {
                -m
            }
        }
        _ => return None,
    };
    let secs = days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec - offset_min * 60;
    let total = secs.checked_mul(1000)?.checked_add(ms)?;
    u64::try_from(total).ok()
}

// ───────────────────────── 훑기 ─────────────────────────

/// 로그를 읽을 수 있었는지. `NoLogs`·`Unreadable`이면 발동 횟수는 "0회"가 아니라 "측정 안 됨"이에요.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStatus {
    /// 로그 파일을 하나 이상 읽었어요.
    Available,
    /// 로그 폴더나 파일이 없어요 (그 에이전트를 안 쓰거나, 로그를 지웠거나).
    NoLogs,
    /// 파일은 있는데 하나도 읽지 못했어요 (권한 등).
    Unreadable,
}

/// 훑은 결과.
#[derive(Debug, Clone)]
pub struct Usage {
    pub status: LogStatus,
    /// 읽은 어댑터 id (`claude-code`)
    pub sources: Vec<&'static str>,
    /// 로그가 있는 에이전트 — 이 에이전트의 설치 위치에 있는 스킬만 죽었는지 판단해요.
    pub agents: Vec<Agent>,
    /// 찾아본 폴더 (있는 것만)
    pub roots: Vec<PathBuf>,
    /// 찾은 로그 파일 수
    pub files: usize,
    /// 열지 못한 파일 수
    pub files_failed: usize,
    /// 깨져서 건너뛴 줄 수
    pub bad_lines: usize,
    /// 남아 있는 로그 중 가장 이른 시각 (epoch ms). 로그가 며칠치인지 알려줘요.
    pub earliest: Option<u64>,
    /// 스킬 이름(다듬은 것) → 발동 시각들 (오름차순)
    by_skill: BTreeMap<String, Vec<u64>>,
}

impl Usage {
    /// 로그가 없을 때의 빈 결과.
    pub fn none(status: LogStatus) -> Self {
        Usage { status, sources: Vec::new(), agents: Vec::new(), roots: Vec::new(), files: 0, files_failed: 0, bad_lines: 0, earliest: None, by_skill: BTreeMap::new() }
    }

    pub fn measured(&self) -> bool {
        self.status == LogStatus::Available
    }

    /// 이름들(폴더 이름, SKILL.md name) 중 하나로 불린 발동 시각을 모아요. 같은 이름을 두 번 줘도 한 번만 세요.
    fn times<'a>(&'a self, names: &[&str]) -> impl Iterator<Item = u64> + 'a {
        let mut keys: Vec<String> = names.iter().map(|n| normalize_name(n)).filter(|n| !n.is_empty()).collect();
        keys.sort();
        keys.dedup();
        keys.into_iter().flat_map(move |k| self.by_skill.get(&k).cloned().unwrap_or_default())
    }

    /// `since`(epoch ms) 이후 발동 횟수.
    pub fn count_since(&self, names: &[&str], since: u64) -> u32 {
        self.times(names).filter(|t| *t >= since).count() as u32
    }

    /// 마지막 발동 시각.
    pub fn last(&self, names: &[&str]) -> Option<u64> {
        self.times(names).max()
    }

    /// 로그에 나온 스킬 이름 수 (라이브러리에 없는 것도 포함).
    pub fn distinct_skills(&self) -> usize {
        self.by_skill.len()
    }

    /// 테스트·미리보기용: 발동 목록에서 바로 만들어요.
    pub fn from_invocations(list: Vec<Invocation>, earliest: Option<u64>, agents: Vec<Agent>) -> Self {
        let mut u = Usage::none(LogStatus::Available);
        u.agents = agents;
        u.earliest = earliest;
        u.absorb(list);
        u
    }

    fn absorb(&mut self, list: Vec<Invocation>) {
        let mut seen = HashSet::new();
        for inv in list {
            if seen.insert(inv.id) {
                self.by_skill.entry(inv.skill).or_default().push(inv.at);
            }
        }
        for v in self.by_skill.values_mut() {
            v.sort_unstable();
        }
    }
}

#[derive(Debug, Clone)]
struct FileScan {
    len: u64,
    mtime: u64,
    first_ts: Option<u64>,
    invocations: Vec<Invocation>,
    bad_lines: usize,
}

/// 파일별 읽은 결과를 기억해요. 크기·수정 시각이 그대로인 파일은 다시 읽지 않아요.
#[derive(Debug, Default)]
pub struct ScanCache {
    files: HashMap<PathBuf, FileScan>,
}

impl ScanCache {
    pub fn len(&self) -> usize {
        self.files.len()
    }
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

/// 폴더 아래 트랜스크립트 파일을 모아요. 심볼릭 링크는 따라가지 않고, 못 읽는 폴더는 건너뛰어요.
fn collect(dir: &Path, adapter: &dyn TranscriptAdapter, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        // file_type()은 링크를 따라가지 않아요. 링크는 순환·바깥 폴더 위험이 있어서 건너뛰어요.
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let path = e.path();
        if ft.is_dir() {
            collect(&path, adapter, out, depth + 1);
        } else if ft.is_file() && adapter.is_transcript(&path) {
            out.push(path);
        }
    }
}

fn scan_file(path: &Path, adapter: &dyn TranscriptAdapter, len: u64, mtime: u64) -> std::io::Result<FileScan> {
    let mut r = BufReader::with_capacity(64 * 1024, fs::File::open(path)?);
    let mut buf: Vec<u8> = Vec::new();
    let mut out = FileScan { len, mtime, first_ts: None, invocations: Vec::new(), bad_lines: 0 };
    let mut n = 0usize;
    loop {
        buf.clear();
        // 읽다가 오류가 나면(권한이 바뀌었거나 파일이 잘렸거나) 거기까지 읽은 것만 써요.
        match r.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = buf.strip_suffix(b"\n").unwrap_or(&buf);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        n += 1;
        if out.first_ts.is_none() && n <= HEAD_LINES {
            out.first_ts = adapter.record_time(line);
        }
        let parsed = adapter.parse_line(line);
        if parsed.bad {
            out.bad_lines += 1;
        }
        out.invocations.extend(parsed.invocations);
    }
    Ok(out)
}

/// 어댑터들의 로그 폴더를 훑어서 최근 `lookback_days`일의 스킬 발동을 모아요.
///
/// - 폴더가 없거나 파일이 하나도 없으면 [`LogStatus::NoLogs`], 다 못 읽었으면 [`LogStatus::Unreadable`].
/// - 권한 오류·심볼릭 링크·깨진 줄은 건너뛰어요. 절대 패닉하지 않아요.
/// - `lookback_days`보다 오래 수정되지 않은 파일은 열지 않아요 (그 안의 기록은 어차피 기간 밖이에요).
pub fn scan(adapters: &[&dyn TranscriptAdapter], env: &LogEnv, now_ms: u64, lookback_days: u32, cache: &mut ScanCache) -> Usage {
    let cutoff = now_ms.saturating_sub(lookback_days as u64 * DAY_MS);
    let mut usage = Usage::none(LogStatus::NoLogs);
    let mut all: Vec<Invocation> = Vec::new();
    let mut opened = 0usize;
    let mut alive: HashSet<PathBuf> = HashSet::new();

    for a in adapters {
        let mut found_any = false;
        for root in a.roots(env) {
            // 뿌리 폴더 자체가 링크인 건 괜찮아요 (~/.claude를 dotfiles로 링크해 두는 경우).
            if !root.is_dir() {
                continue;
            }
            let mut files = Vec::new();
            collect(&root, *a, &mut files, 0);
            if !usage.roots.contains(&root) {
                usage.roots.push(root);
            }
            for path in files {
                if !alive.insert(path.clone()) {
                    continue;
                }
                usage.files += 1;
                found_any = true;
                let Ok(meta) = fs::metadata(&path) else {
                    usage.files_failed += 1;
                    continue;
                };
                let (len, mtime) = (meta.len(), fsutil::mtime_ms(&meta));
                if mtime != 0 && mtime < cutoff {
                    // 기간 전에 끝난 세션이에요. 열지 않고 "로그가 그때부터는 있다"는 것만 기억해요.
                    usage.earliest = Some(usage.earliest.map_or(mtime, |e| e.min(mtime)));
                    opened += 1;
                    continue;
                }
                let fresh = cache.files.get(&path).is_some_and(|c| c.len == len && c.mtime == mtime);
                if !fresh {
                    match scan_file(&path, *a, len, mtime) {
                        Ok(fs) => {
                            cache.files.insert(path.clone(), fs);
                        }
                        Err(_) => {
                            cache.files.remove(&path);
                            usage.files_failed += 1;
                            continue;
                        }
                    }
                }
                let Some(c) = cache.files.get(&path) else { continue };
                opened += 1;
                usage.bad_lines += c.bad_lines;
                if let Some(t) = c.first_ts.or((mtime != 0).then_some(mtime)) {
                    usage.earliest = Some(usage.earliest.map_or(t, |e| e.min(t)));
                }
                all.extend(c.invocations.iter().filter(|i| i.at >= cutoff && i.at <= now_ms + DAY_MS).cloned());
            }
        }
        if found_any {
            usage.sources.push(a.id());
            if !usage.agents.contains(&a.agent()) {
                usage.agents.push(a.agent());
            }
        }
    }
    cache.files.retain(|p, _| alive.contains(p));

    usage.status = if usage.files == 0 {
        LogStatus::NoLogs
    } else if opened == 0 {
        LogStatus::Unreadable
    } else {
        LogStatus::Available
    };
    if usage.status != LogStatus::Available {
        usage.earliest = None;
        usage.agents.clear();
        return usage;
    }
    usage.absorb(all);
    usage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;

    // 2026-12-04T00:00:00Z
    const NOW: u64 = 1_796_342_400_000;

    fn iso(ms: u64) -> String {
        // 테스트용 역변환: epoch ms → RFC 3339 (UTC)
        let days = (ms / DAY_MS) as i64;
        let rem = ms % DAY_MS;
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3_600_000, rem / 60_000 % 60, rem / 1000 % 60, rem % 1000)
    }

    /// 실제 로그(Claude Code 2.1.336)에서 본 모양 그대로의 Skill 호출 레코드.
    fn skill_call(id: &str, skill: &str, at: u64) -> String {
        format!(
            r#"{{"parentUuid":"779828fe","isSidechain":false,"message":{{"model":"claude","id":"msg_01","type":"message","role":"assistant","content":[{{"type":"tool_use","id":"{id}","name":"Skill","input":{{"skill":"{skill}"}},"caller":{{"type":"direct"}}}}],"stop_reason":"tool_use"}},"type":"assistant","uuid":"u-{id}","timestamp":"{}","cwd":"/home/u/proj","sessionId":"c72a43e7","version":"2.1.336"}}"#,
            iso(at)
        )
    }

    fn env(t: &TestDir) -> LogEnv {
        LogEnv { home: t.path().join("home"), claude_config_dir: None, xdg_config_home: None }
    }

    fn run(t: &TestDir, days: u32) -> Usage {
        scan(&adapters(), &env(t), NOW, days, &mut ScanCache::default())
    }

    #[test]
    fn rfc3339_parses_utc_offsets_and_rejects_junk() {
        assert_eq!(parse_rfc3339_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339_ms("2026-12-04T00:00:00.000Z"), Some(NOW));
        assert_eq!(parse_rfc3339_ms("2026-12-04T08:41:42.492Z"), Some(NOW + 8 * 3_600_000 + 41 * 60_000 + 42_492));
        // 같은 순간을 다른 시간대로 적어도 같아요.
        assert_eq!(parse_rfc3339_ms("2026-12-04T09:00:00+09:00"), Some(NOW));
        assert_eq!(parse_rfc3339_ms("2026-12-03T19:00:00-05:00"), Some(NOW));
        // 소수 자리가 짧거나 길어도 밀리초로 맞춰요.
        assert_eq!(parse_rfc3339_ms("2026-12-04T00:00:00.5Z"), Some(NOW + 500));
        assert_eq!(parse_rfc3339_ms("2026-12-04T00:00:00.123456789Z"), Some(NOW + 123));
        assert_eq!(parse_rfc3339_ms("2024-02-29T12:00:00Z"), Some(1_709_208_000_000));
        for bad in ["", "yesterday", "2026-12-04", "2026-13-04T00:00:00Z", "2026-12-04T25:00:00Z", "2026-12-04T00:00:00", "2026-12-04T00:00:00.Z", "2026-12-04T00:00:00+0900", "１２３４-12-04T00:00:00Z", "1969-12-31T23:59:59Z"] {
            assert_eq!(parse_rfc3339_ms(bad), None, "{bad}");
        }
        assert_eq!(parse_rfc3339_ms(&iso(NOW - 12_345)), Some(NOW - 12_345), "테스트용 역변환도 맞아요");
    }

    #[test]
    fn home_is_resolved_per_os() {
        let get = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|p| p.0 == k).map(|p| PathBuf::from(p.1));
        assert_eq!(home_from_env(get(&[("HOME", "/home/u"), ("USERPROFILE", "C:\\Users\\u")])), Some(PathBuf::from("/home/u")));
        assert_eq!(home_from_env(get(&[("HOME", ""), ("USERPROFILE", "C:\\Users\\u")])), Some(PathBuf::from("C:\\Users\\u")));
        assert_eq!(home_from_env(get(&[("HOMEDRIVE", "C:"), ("HOMEPATH", "\\Users\\u")])), Some(PathBuf::from("C:\\Users\\u")));
        assert_eq!(home_from_env(get(&[("HOMEDRIVE", "C:")])), None);
    }

    #[test]
    fn claude_roots_cover_default_env_override_and_xdg() {
        let e = LogEnv { home: "/home/u".into(), claude_config_dir: Some("/cfg".into()), xdg_config_home: None };
        assert_eq!(
            ClaudeCode.roots(&e),
            vec![PathBuf::from("/cfg/projects"), PathBuf::from("/home/u/.claude/projects"), PathBuf::from("/home/u/.config/claude/projects")]
        );
        let e = LogEnv { home: "/home/u".into(), claude_config_dir: None, xdg_config_home: Some("/x".into()) };
        assert_eq!(ClaudeCode.roots(&e)[1], PathBuf::from("/x/claude/projects"));
        assert!(ClaudeCode.roots(&LogEnv::default()).is_empty(), "홈을 모르면 찾지 않아요");
    }

    #[test]
    fn parses_real_skill_tool_record() {
        let l = ClaudeCode.parse_line(skill_call("toolu_01Cp", "run", NOW).as_bytes());
        assert_eq!(l, Line { invocations: vec![Invocation { skill: "run".into(), at: NOW, id: "toolu_01Cp".into(), source: Source::Tool }], bad: false });
        assert_eq!(ClaudeCode.record_time(skill_call("x", "run", NOW + 5).as_bytes()), Some(NOW + 5));
    }

    #[test]
    fn ignores_lookalikes() {
        let ts = iso(NOW);
        let lines = [
            // 다른 도구
            format!(r#"{{"type":"assistant","timestamp":"{ts}","message":{{"content":[{{"type":"tool_use","id":"t1","name":"Bash","input":{{"command":"echo \"Skill\""}}}}]}}}}"#),
            // 도구 결과 안에 로그 줄이 문자열로 들어 있는 경우 (실제로 본 함정)
            format!(r#"{{"type":"user","timestamp":"{ts}","message":{{"content":[{{"type":"tool_result","tool_use_id":"t1","content":"{{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{{\"skill\":\"run\"}}}}"}}]}}}}"#),
            // 스킬 결과 레코드
            format!(r#"{{"type":"user","timestamp":"{ts}","toolUseResult":{{"success":true,"commandName":"run"}},"message":{{"content":[{{"type":"tool_result","tool_use_id":"t2","content":"Launching skill: run"}}]}}}}"#),
            // 쓴 도구 요약
            r#"{"type":"tools-used","tools":["Bash","Read","Skill"],"sessionId":"s"}"#.to_string(),
            // 글 블록에서 Skill을 말만 한 경우
            format!(r#"{{"type":"assistant","timestamp":"{ts}","message":{{"content":[{{"type":"text","text":"I'll call the \"Skill\" tool."}}]}}}}"#),
            // 시각이 없는 호출은 어느 기간인지 몰라서 버려요.
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t3","name":"Skill","input":{"skill":"run"}}]}}"#.to_string(),
            // 이름이 없는 호출
            format!(r#"{{"type":"assistant","timestamp":"{ts}","message":{{"content":[{{"type":"tool_use","id":"t4","name":"Skill","input":{{}}}}]}}}}"#),
            // 관계없는 줄은 JSON이 깨져 있어도 읽지 않으니 bad가 아니에요.
            "{ not json at all".to_string(),
        ];
        for l in &lines {
            assert_eq!(ClaudeCode.parse_line(l.as_bytes()), Line::default(), "{l}");
        }
    }

    #[test]
    fn broken_relevant_lines_are_flagged_not_fatal() {
        for l in [&br#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Skill","inp"#[..], b"\"Skill\"\xff\xfe{", b"\"Skill\""] {
            let r = ClaudeCode.parse_line(l);
            assert!(r.invocations.is_empty());
        }
        assert!(ClaudeCode.parse_line(br#"{"name":"Skill""#).bad);
        // 모양이 엉뚱해도(배열·숫자) 패닉하지 않아요.
        for l in [r#"["Skill"]"#, r#"{"type":"assistant","timestamp":5,"message":"Skill \"Skill\""}"#, r#"{"type":"assistant","timestamp":"2026-12-04T00:00:00Z","message":{"content":"\"Skill\""}}"#] {
            assert_eq!(ClaudeCode.parse_line(l.as_bytes()), Line::default(), "{l}");
        }
        // 너무 긴 줄은 읽지 않아요.
        let mut big = skill_call("big", "run", NOW).into_bytes();
        big.extend(std::iter::repeat_n(b' ', MAX_LINE_BYTES));
        assert_eq!(ClaudeCode.parse_line(&big), Line::default());
    }

    #[test]
    fn legacy_input_keys_and_several_calls_in_one_record() {
        let ts = iso(NOW);
        let l = format!(
            r#"{{"type":"assistant","uuid":"U","timestamp":"{ts}","message":{{"content":[{{"type":"text","text":"ok"}},{{"type":"tool_use","id":"a","name":"Skill","input":{{"command":"/PDF-Tools "}}}},{{"type":"tool_use","name":"Skill","input":{{"name":"docx"}}}}]}}}}"#
        );
        let r = ClaudeCode.parse_line(l.as_bytes());
        let got: Vec<(&str, &str)> = r.invocations.iter().map(|i| (i.skill.as_str(), i.id.as_str())).collect();
        assert_eq!(got, vec![("pdf-tools", "a"), ("docx", "U#2")], "이름은 다듬고, id가 없으면 레코드 uuid로 만들어요");
    }

    #[test]
    fn slash_commands_follow_the_published_shape() {
        // 이 모양은 공개된 형식을 따른 fixture예요 (실제 로그에서 확인하지 못했어요).
        let ts = iso(NOW);
        let s = format!(r#"{{"type":"user","uuid":"u1","timestamp":"{ts}","message":{{"role":"user","content":"<command-message>pdf-tools</command-message>\n<command-name>/pdf-tools</command-name>\n<command-args>a.pdf</command-args>"}}}}"#);
        let r = ClaudeCode.parse_line(s.as_bytes());
        assert_eq!(r.invocations, vec![Invocation { skill: "pdf-tools".into(), at: NOW, id: "u1/slash#0".into(), source: Source::Slash }]);
        let blocks = format!(r#"{{"type":"user","uuid":"u2","timestamp":"{ts}","message":{{"content":[{{"type":"text","text":"<command-name>/commit</command-name>"}}]}}}}"#);
        assert_eq!(ClaudeCode.parse_line(blocks.as_bytes()).invocations[0].skill, "commit");
        // 스킬 본문을 싣는 메타 레코드, 닫히지 않은 태그, 이름 같지 않은 내용은 세지 않아요.
        for l in [
            format!(r#"{{"type":"user","isMeta":true,"timestamp":"{ts}","message":{{"content":"<command-name>/x</command-name>"}}}}"#),
            format!(r#"{{"type":"user","timestamp":"{ts}","message":{{"content":"<command-name>/x"}}}}"#),
            format!(r#"{{"type":"user","timestamp":"{ts}","message":{{"content":"<command-name>not a name</command-name>"}}}}"#),
            format!(r#"{{"type":"assistant","timestamp":"{ts}","message":{{"content":[{{"type":"text","text":"<command-name>/x</command-name>"}}]}}}}"#),
            // 실제 로그에서 본 오탐: 대화 요약 레코드가 태그를 글 중간에 인용해요. 요약이 아니어도 글 중간의 태그는 명령이 아니에요.
            format!(r#"{{"type":"user","isCompactSummary":true,"isVisibleInTranscriptOnly":true,"uuid":"s","timestamp":"{ts}","message":{{"role":"user","content":"Summary: slash commands look like `<command-name>/name</command-name>`"}}}}"#),
            format!(r#"{{"type":"user","isCompactSummary":true,"timestamp":"{ts}","message":{{"content":"<command-name>/x</command-name>"}}}}"#),
            format!(r#"{{"type":"user","timestamp":"{ts}","message":{{"content":"what does <command-name>/x</command-name> mean?"}}}}"#),
        ] {
            assert!(ClaudeCode.parse_line(l.as_bytes()).invocations.is_empty(), "{l}");
        }
    }

    #[test]
    fn no_logs_is_unmeasured_not_zero() {
        let t = TestDir::new("tr-none");
        let u = run(&t, 90);
        assert_eq!(u.status, LogStatus::NoLogs);
        assert!(!u.measured() && u.roots.is_empty() && u.agents.is_empty());
        // 폴더는 있는데 비어 있어도 마찬가지예요.
        std::fs::create_dir_all(t.path().join("home/.claude/projects/-p")).unwrap();
        t.write("home/.claude/projects/-p/notes.txt", "jsonl이 아니에요");
        let u = run(&t, 90);
        assert_eq!((u.status, u.files), (LogStatus::NoLogs, 0));
        assert_eq!(u.roots.len(), 1);
    }

    #[test]
    fn counts_30_and_90_day_windows() {
        let t = TestDir::new("tr-win");
        let mut a = String::new();
        // 첫 줄: 스킬과 관계없는 레코드 (로그가 언제부터 있는지 알려줘요)
        a.push_str(&format!("{{\"type\":\"user\",\"timestamp\":\"{}\",\"message\":{{\"content\":\"hi\"}}}}\n", iso(NOW - 100 * DAY_MS)));
        for (id, skill, days) in [("a1", "pdf-tools", 1), ("a2", "pdf-tools", 29), ("a3", "pdf-tools", 31), ("a4", "pdf-tools", 89), ("a5", "pdf-tools", 95), ("a6", "commit-message", 45)] {
            a.push_str(&skill_call(id, skill, NOW - days * DAY_MS));
            a.push('\n');
        }
        t.write("home/.claude/projects/-home-u-proj/s1.jsonl", &a);
        // 하위 에이전트 로그도 읽어요.
        t.write("home/.claude/projects/-home-u-proj/s1/subagents/agent-1.jsonl", &format!("{}\n", skill_call("b1", "pdf-tools", NOW - 2 * DAY_MS)));

        let u = run(&t, 90);
        assert_eq!(u.status, LogStatus::Available);
        assert_eq!((u.files, u.files_failed, u.bad_lines), (2, 0, 0));
        assert_eq!(u.sources, vec!["claude-code"]);
        assert_eq!(u.agents, vec![Agent::ClaudeCode]);
        assert_eq!(u.count_since(&["pdf-tools"], NOW - 30 * DAY_MS), 3);
        assert_eq!(u.count_since(&["pdf-tools"], NOW - 90 * DAY_MS), 5, "95일 전 것은 기간 밖이에요");
        assert_eq!(u.last(&["pdf-tools"]), Some(NOW - DAY_MS));
        assert_eq!(u.count_since(&["commit-message"], NOW - 30 * DAY_MS), 0);
        assert_eq!(u.count_since(&["commit-message"], NOW - 90 * DAY_MS), 1);
        // 설치돼 있지만 한 번도 안 불린 스킬: 측정됐고 0회예요.
        assert_eq!(u.count_since(&["never-used"], 0), 0);
        assert_eq!(u.last(&["never-used"]), None);
        assert_eq!(u.earliest, Some(NOW - 100 * DAY_MS));
        assert_eq!(u.distinct_skills(), 2);
    }

    #[test]
    fn matches_folder_name_or_frontmatter_name_once() {
        let u = Usage::from_invocations(
            vec![
                Invocation { skill: "session-start-hook".into(), at: NOW, id: "1".into(), source: Source::Tool },
                Invocation { skill: "startup-hook-skill".into(), at: NOW - 5, id: "2".into(), source: Source::Slash },
                Invocation { skill: "plugin:session-start-hook".into(), at: NOW, id: "3".into(), source: Source::Tool },
            ],
            None,
            vec![Agent::ClaudeCode],
        );
        assert_eq!(u.count_since(&["session-start-hook", "Startup-Hook-Skill"], 0), 2);
        assert_eq!(u.count_since(&["session-start-hook", "session-start-hook"], 0), 1, "이름이 같으면 한 번만 세요");
        assert_eq!(u.count_since(&["", "  "], 0), 0);
    }

    #[test]
    fn duplicates_across_resumed_sessions_count_once() {
        let t = TestDir::new("tr-dup");
        let call = skill_call("same-id", "pdf-tools", NOW - DAY_MS);
        t.write("home/.claude/projects/-p/s1.jsonl", &format!("{call}\n"));
        t.write("home/.claude/projects/-p/s2.jsonl", &format!("{call}\n{}\n", skill_call("other", "pdf-tools", NOW - DAY_MS)));
        assert_eq!(run(&t, 90).count_since(&["pdf-tools"], 0), 2);
    }

    #[test]
    fn broken_lines_blank_lines_crlf_and_partial_tail_are_skipped() {
        let t = TestDir::new("tr-bad");
        let cut = skill_call("cut", "pdf-tools", NOW);
        let body = format!(
            "{}\r\n\n{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"Skill\",\"inp\n\u{feff}garbage \"Skill\" line\n{}\n{}",
            skill_call("ok1", "pdf-tools", NOW - DAY_MS),
            skill_call("ok2", "pdf-tools", NOW - 2 * DAY_MS),
            // 쓰는 중이라 줄바꿈 없이 잘린 마지막 줄 ("Skill"까지는 쓰였어요)
            cut.split_at(cut.find("\"input\"").unwrap() + 9).0
        );
        t.write("home/.claude/projects/-p/s.jsonl", &body);
        std::fs::write(t.path().join("home/.claude/projects/-p/bin.jsonl"), [0u8, 159, 146, 150, b'\n', b'"', b'S', b'k', b'i', b'l', b'l', b'"', 0xff]).unwrap();
        std::fs::write(t.path().join("home/.claude/projects/-p/empty.jsonl"), b"").unwrap();
        let u = run(&t, 90);
        assert_eq!(u.status, LogStatus::Available);
        assert_eq!(u.count_since(&["pdf-tools"], 0), 2);
        assert_eq!(u.files, 3);
        assert_eq!(u.bad_lines, 4, "깨진 줄 2 + 잘린 줄 1 + 바이너리 1");
    }

    #[test]
    fn old_files_are_not_opened_but_extend_coverage() {
        let t = TestDir::new("tr-old");
        let p = t.write("home/.claude/projects/-p/old.jsonl", &format!("{}\n", skill_call("o1", "pdf-tools", NOW - 5 * DAY_MS)));
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_millis(NOW - 200 * DAY_MS);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(old).unwrap();
        let u = run(&t, 90);
        // 파일이 기간 전에 마지막으로 바뀌었으니 열지 않아요 → 그 안의 호출은 세지 않아요.
        assert_eq!(u.status, LogStatus::Available);
        assert_eq!(u.count_since(&["pdf-tools"], 0), 0);
        assert_eq!(u.earliest, Some(NOW - 200 * DAY_MS));
    }

    #[test]
    fn cache_skips_unchanged_files_and_drops_deleted_ones() {
        let t = TestDir::new("tr-cache");
        let p = t.write("home/.claude/projects/-p/s.jsonl", &format!("{}\n", skill_call("c1", "pdf-tools", NOW - DAY_MS)));
        t.write("home/.claude/projects/-p/gone.jsonl", &format!("{}\n", skill_call("g1", "docx", NOW - DAY_MS)));
        let mut cache = ScanCache::default();
        let e = env(&t);
        let u = scan(&adapters(), &e, NOW, 90, &mut cache);
        assert_eq!((u.count_since(&["pdf-tools"], 0), u.count_since(&["docx"], 0), cache.len()), (1, 1, 2));

        // 크기·수정 시각이 같으면 캐시를 써요: 캐시를 직접 바꿔 보면 그 값이 나와요.
        cache.files.get_mut(&p).unwrap().invocations.push(Invocation { skill: "pdf-tools".into(), at: NOW - DAY_MS, id: "from-cache".into(), source: Source::Tool });
        assert_eq!(scan(&adapters(), &e, NOW, 90, &mut cache).count_since(&["pdf-tools"], 0), 2);

        // 파일이 자라면 다시 읽고, 지워진 파일은 캐시에서도 빠져요.
        let mut body = std::fs::read_to_string(&p).unwrap();
        body.push_str(&format!("{}\n{}\n", skill_call("c2", "pdf-tools", NOW), skill_call("c3", "pdf-tools", NOW)));
        std::fs::write(&p, body).unwrap();
        std::fs::remove_file(t.path().join("home/.claude/projects/-p/gone.jsonl")).unwrap();
        let u = scan(&adapters(), &e, NOW, 90, &mut cache);
        assert_eq!((u.count_since(&["pdf-tools"], 0), u.count_since(&["docx"], 0), cache.len()), (3, 0, 1));
        assert!(!cache.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_and_unreadable_files_never_crash() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let t = TestDir::new("tr-perm");
        let proj = t.path().join("home/.claude/projects/-p");
        t.write("home/.claude/projects/-p/ok.jsonl", &format!("{}\n", skill_call("k1", "pdf-tools", NOW - DAY_MS)));
        // 바깥 폴더를 가리키는 링크, 자기 자신을 도는 링크, 파일 링크, 깨진 링크
        t.write("outside/x.jsonl", &format!("{}\n", skill_call("out", "pdf-tools", NOW - DAY_MS)));
        symlink(t.path().join("outside"), proj.join("linked-dir")).unwrap();
        symlink(&proj, proj.join("loop")).unwrap();
        symlink(t.path().join("outside/x.jsonl"), proj.join("linked.jsonl")).unwrap();
        symlink(t.path().join("nowhere"), proj.join("broken.jsonl")).unwrap();
        // 읽을 수 없는 파일과 폴더
        let locked = t.write("home/.claude/projects/-p/locked.jsonl", &format!("{}\n", skill_call("l1", "pdf-tools", NOW - DAY_MS)));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let dir = t.path().join("home/.claude/projects/-secret");
        t.write("home/.claude/projects/-secret/s.jsonl", &format!("{}\n", skill_call("s1", "pdf-tools", NOW - DAY_MS)));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();

        let u = run(&t, 90);

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(u.status, LogStatus::Available);
        // root로 돌리면 권한 0이어도 읽혀요. 어느 쪽이든 링크 너머는 세지 않고, 죽지 않아요.
        let root = std::fs::File::open(&locked).is_ok() && u.files_failed == 0;
        if root {
            assert!(u.count_since(&["pdf-tools"], 0) >= 1);
        } else {
            assert_eq!(u.count_since(&["pdf-tools"], 0), 1);
            assert_eq!(u.files_failed, 1);
        }
        assert!(u.files <= 3, "링크는 파일로 세지 않아요: {}", u.files);

        // 전부 못 읽으면 "측정 안 됨"이에요 (0회가 아니라).
        let t2 = TestDir::new("tr-unread");
        let only = t2.write("home/.claude/projects/-p/only.jsonl", &format!("{}\n", skill_call("z", "pdf-tools", NOW - DAY_MS)));
        std::fs::set_permissions(&only, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::File::open(&only).is_ok();
        let u = run(&t2, 90);
        std::fs::set_permissions(&only, std::fs::Permissions::from_mode(0o644)).unwrap();
        if !readable {
            assert_eq!(u.status, LogStatus::Unreadable);
            assert!(!u.measured() && u.agents.is_empty());
        }
    }

    #[test]
    fn claude_config_dir_is_searched_and_roots_are_not_double_counted() {
        let t = TestDir::new("tr-cfg");
        t.write("cfg/projects/-p/s.jsonl", &format!("{}\n", skill_call("x1", "pdf-tools", NOW - DAY_MS)));
        // CLAUDE_CONFIG_DIR가 기본 위치와 같아도 한 번만 읽어요.
        let e = LogEnv { home: t.path().join("home"), claude_config_dir: Some(t.path().join("cfg")), xdg_config_home: None };
        let u = scan(&adapters(), &e, NOW, 90, &mut ScanCache::default());
        assert_eq!((u.files, u.count_since(&["pdf-tools"], 0)), (1, 1));
        let same = LogEnv { home: t.path().to_path_buf(), claude_config_dir: Some(t.path().join(".claude")), xdg_config_home: None };
        t.write(".claude/projects/-p/s.jsonl", &format!("{}\n", skill_call("y1", "pdf-tools", NOW - DAY_MS)));
        let u = scan(&adapters(), &same, NOW, 90, &mut ScanCache::default());
        assert_eq!((u.files, u.roots.len()), (1, 1));
    }

    #[test]
    fn future_timestamps_beyond_a_day_are_ignored() {
        let t = TestDir::new("tr-future");
        t.write(
            "home/.claude/projects/-p/s.jsonl",
            &format!("{}\n{}\n", skill_call("f1", "pdf-tools", NOW + 10 * DAY_MS), skill_call("f2", "pdf-tools", NOW + 3_600_000)),
        );
        assert_eq!(run(&t, 30).count_since(&["pdf-tools"], 0), 1, "시계가 조금 어긋난 건 받아요");
    }
}
