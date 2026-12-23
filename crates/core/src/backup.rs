//! JSON 백업: 스킬을 파일 하나로 내보내고, 검증한 뒤 되돌려요. 서버를 거치지 않아요.
//!
//! - 스킬마다 SHA-256 체크섬이 있어요: `sha256`을 뺀 스킬 객체를 공백 없는 JSON(필드 순서 그대로)으로 적은 것의 해시예요.
//! - 비밀값과 이 컴퓨터의 경로는 담지 않아요. 글에 든 토큰·비밀 키는 `REDACTED`로, 홈 폴더는 `~`로 바꾸고(`redacted`),
//!   `.env`·개인 키처럼 비밀을 담는 파일은 빼요(`omitted`). 알려진 모양만 찾을 수 있어서 완벽하지는 않아요.
//! - 읽을 때는 파일을 믿지 않아요. 이름·경로를 검사하고, 보안 검사와 저장은 앱(src-tauri)의 가져오기 게이트가 해요.

use crate::fsutil::{self, join_rel, safe_rel};
use crate::library::{self, Library};
use crate::skill::{self, SKILL_FILE};
use base64::{engine::general_purpose::STANDARD, Engine};
use regress::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::LazyLock;

pub const FORMAT: &str = "skills-library-backup";
pub const VERSION: u32 = 1;
/// 백업 파일 하나의 최대 크기. 내보낼 때와 읽을 때 같은 값을 써요.
pub const MAX_BYTES: u64 = 100 * 1024 * 1024;
const REDACTED: &str = "REDACTED";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub format: String,
    pub version: u32,
    /// ISO 8601 (UTC)
    pub exported_at: String,
    pub skills: Vec<BackupSkill>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSkill {
    /// 라이브러리 폴더 이름. 이 앱에서는 이게 스킬의 id예요.
    pub slug: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    /// SKILL.md 원문
    pub skill_md: String,
    /// 딸린 파일 (SKILL.md 빼고)
    pub files: Vec<BackupFile>,
    /// 비밀값·컴퓨터 경로를 가린 파일
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redacted: Vec<String>,
    /// 백업에 담지 않은 파일
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupFile {
    /// 스킬 폴더 기준 상대 경로 ('/' 구분)
    pub path: String,
    pub encoding: Encoding,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "base64")]
    Base64,
}

impl BackupSkill {
    fn checksum(&self) -> String {
        let bare = BackupSkill { sha256: String::new(), ..self.clone() };
        let json = serde_json::to_vec(&bare).unwrap_or_default();
        Sha256::digest(&json).iter().map(|b| format!("{b:02x}")).collect()
    }
}

// ───────────────────────── 비밀값·경로 가리기 ─────────────────────────

struct Secret {
    re: Regex,
    /// 이름만 보고 고른 값(`password = …`)이라, 예시처럼 보이면 그대로 둬요.
    guess: bool,
}

/// 묶음 1이 있으면 그 부분만, 없으면 맞은 글 전체를 가려요.
static SECRETS: LazyLock<Vec<Secret>> = LazyLock::new(|| {
    const KEY: &str = r"(?:api[_-]?key|access[_-]?key|private[_-]?key|secret(?:[_-]?(?:access[_-]?)?key)?|token|passw(?:or)?d|pwd)";
    const MIXED: &str = r#"(?=[^\s"']{0,200}\d)(?=[^\s"']{0,200}[a-z])"#;
    let known = [
        r"-----BEGIN [A-Z ]{0,30}PRIVATE KEY(?: BLOCK)?-----(?:(?!-----)[\s\S]){20,20000}-----END [A-Z ]{0,30}PRIVATE KEY(?: BLOCK)?-----",
        // 끝 표시가 잘려 나간 개인 키
        r"-----BEGIN [A-Z ]{0,30}PRIVATE KEY-----[\s\\rn]{0,8}[A-Za-z0-9+/=]{40,}[A-Za-z0-9+/=\s\\]{0,20000}",
        r"\bgh[pousr]_[A-Za-z0-9]{30,255}",
        r"\bgithub_pat_[A-Za-z0-9_]{30,255}",
        r"\bglpat-[\w-]{20,}",
        r"\bsk-(?=[\w-]{0,200}\d)[\w-]{20,}",
        r"\b[srw]k_live_[A-Za-z0-9]{16,}",
        r"\bwhsec_[A-Za-z0-9]{24,}",
        r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
        r"\bAIza[\w-]{35}",
        r"\bxox[abeprs]-[A-Za-z0-9-]{10,}",
        r"\bxapp-[A-Za-z0-9-]{20,}",
        r"\bhooks\.slack\.com/services/[A-Za-z0-9/]{20,}",
        r"\bnpm_[A-Za-z0-9]{36}",
        r"\bpypi-[\w-]{50,}",
        r"\bhf_[A-Za-z0-9]{30,}",
        r"\beyJ[\w-]{10,}\.eyJ[\w-]{10,}\.[\w-]{10,}",
    ];
    let guess = [
        format!(r#"{KEY}["']?\s{{0,3}}(?:=>|=|:)\s{{0,3}}["']{MIXED}([^\s"']{{8,200}})["']"#),
        format!(r#"{KEY}["']?\s{{0,3}}(?:=>|=|:)\s{{0,3}}{MIXED}([\w+/=-]{{16,200}})(?![\w.(\[+/=-])"#),
        format!(r"\bbearer\s{{1,3}}{MIXED}([\w.+/=~-]{{16,}})"),
        r"\b[a-z][a-z0-9+.-]{1,20}://[^\s/:@]{1,100}:([^\s/@]{3,100})@".to_string(),
    ];
    let rx = |p: &str, flags: &str| Regex::with_flags(p, flags).unwrap_or_else(|e| panic!("bad pattern /{p}/: {e}"));
    known
        .iter()
        .map(|p| Secret { re: rx(p, ""), guess: false })
        .chain(guess.iter().map(|p| Secret { re: rx(p, "i"), guess: true }))
        .collect()
});

/// `your-api-key`, `${TOKEN}`, `<token>`처럼 자리만 잡아 둔 값.
fn is_placeholder(v: &str) -> bool {
    let v = v.to_ascii_lowercase();
    ["your", "example", "placeholder", "changeme", "xxxx", "****", "redacted", "<", "$", "{", "://"].iter().any(|p| v.contains(p))
        || matches!(v.as_str(), "password" | "pass" | "passwd" | "pwd" | "secret" | "token")
}

fn redact_secrets(text: &str) -> Option<String> {
    let mut out: Option<String> = None;
    for s in SECRETS.iter() {
        let cur = out.as_deref().unwrap_or(text);
        let (mut next, mut last) = (String::new(), 0);
        for m in s.re.find_iter(cur) {
            let r = m.group(1).unwrap_or_else(|| m.range());
            if s.guess && is_placeholder(&cur[r.clone()]) {
                continue;
            }
            next.push_str(&cur[last..r.start]);
            next.push_str(REDACTED);
            last = r.end;
        }
        if last > 0 {
            next.push_str(&cur[last..]);
            out = Some(next);
        }
    }
    out
}

/// 이 컴퓨터를 드러내는 폴더와 그 대신 적을 글. 긴 경로를 먼저 바꿔요.
pub struct Scrubber {
    paths: Vec<(String, &'static str)>,
}

impl Scrubber {
    pub fn new(home: &Path, library: &Path) -> Scrubber {
        let mut paths = Vec::new();
        for (dir, to) in [(home, "~"), (library, "[library]")] {
            let p = dir.to_string_lossy().trim_end_matches(['/', '\\']).to_ascii_lowercase();
            // 홈 안의 라이브러리는 `~/…`로 충분해요. 너무 짧은 경로(`/`, `C:`)는 바꾸지 않아요.
            if p.len() < 4 || (to != "~" && dir.starts_with(home)) {
                continue;
            }
            // Windows 경로는 `\`, `/`, 코드 안의 `\\`로 적혀 있을 수 있어요.
            for v in [p.clone(), p.replace('\\', "/"), p.replace('\\', "\\\\")] {
                if !paths.iter().any(|(x, _)| *x == v) {
                    paths.push((v, to));
                }
            }
        }
        paths.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        Scrubber { paths }
    }

    fn scrub_paths(&self, text: &str) -> Option<String> {
        let mut out: Option<String> = None;
        for (path, to) in &self.paths {
            let cur = out.as_deref().unwrap_or(text);
            let lower = cur.to_ascii_lowercase();
            let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let (mut next, mut last) = (String::new(), 0);
            for (at, _) in lower.match_indices(path.as_str()) {
                let end = at + path.len();
                // `/home/me`가 `/home/menu`나 `site/home/me`에 걸리지 않게 앞뒤를 봐요.
                if word(lower[..at].chars().next_back()) || word(lower[end..].chars().next()) {
                    continue;
                }
                next.push_str(&cur[last..at]);
                next.push_str(to);
                last = end;
            }
            if last > 0 {
                next.push_str(&cur[last..]);
                out = Some(next);
            }
        }
        out
    }

    /// 비밀값과 컴퓨터 경로를 가린 글. 가릴 게 없으면 `None`이에요.
    pub fn scrub(&self, text: &str) -> Option<String> {
        let a = redact_secrets(text);
        let b = self.scrub_paths(a.as_deref().unwrap_or(text));
        b.or(a)
    }
}

/// 이름만 봐도 비밀을 담는 파일이에요. 내용을 보지 않고 빼요.
fn is_secret_file(rel: &str) -> bool {
    let rel = rel.to_ascii_lowercase();
    let mut parts: Vec<&str> = rel.split('/').collect();
    let name = parts.pop().unwrap_or("");
    if parts.iter().any(|p| matches!(*p, ".ssh" | ".aws" | ".gnupg")) {
        return true;
    }
    if name == ".env" || name.starts_with(".env.") {
        return ![".example", ".sample", ".template"].iter().any(|s| name.ends_with(s));
    }
    matches!(
        name,
        "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519" | ".netrc" | "_netrc" | ".npmrc" | ".pypirc" | ".git-credentials"
            | "credentials" | "credentials.json" | "secrets.json" | "secrets.yaml" | "secrets.yml" | "secrets.toml" | "token.json"
    ) || [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore", ".ppk"].iter().any(|e| name.ends_with(e))
}

// ───────────────────────── 내보내기 ─────────────────────────

/// `1970-01-01T00:00:00Z` 모양 (UTC).
pub fn iso_utc(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, s) = ((secs / 86_400) as i64, secs % 86_400);
    // Howard Hinnant의 civil_from_days
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

fn export_skill(lib: &Library, slug: &str, scrub: &Scrubber) -> Result<BackupSkill, String> {
    Library::check_slug(slug)?;
    let dir = lib.path(slug);
    let read_error = |e: std::io::Error| tr!("{slug}: 스킬을 읽지 못했어요 — {e}", "{slug}: could not read the skill — {e}");
    let root = dir.canonicalize().map_err(read_error)?;
    let (mut skill_md, mut files, mut redacted, mut omitted) = (None, Vec::new(), Vec::new(), Vec::new());
    let listed = fsutil::list_files(&dir).map_err(read_error)?;
    let has_upper = listed.iter().any(|f| f == SKILL_FILE);
    for rel in listed {
        let abs = join_rel(&dir, &rel);
        // 스킬 폴더 밖을 가리키는 링크(예: ~/.ssh/config)와 다른 컴퓨터에서 못 쓰는 이름은 담지 않아요.
        let inside = abs.canonicalize().is_ok_and(|p| p.starts_with(&root));
        if !inside || !safe_rel(&rel) || rel.contains('\\') || is_secret_file(&rel) {
            omitted.push(rel);
            continue;
        }
        let bytes = fs::read(&abs).map_err(read_error)?;
        // 예전 이름 규칙(skill.md)은 가져오기와 같이 SKILL.md로 맞춰요.
        let is_main = rel == SKILL_FILE || (rel == "skill.md" && !has_upper);
        // NUL이 든 파일은 UTF-8로 읽혀도 바이너리로 봐요. BOM 없는 UTF-16 영문이 그래요.
        let text = if bytes.contains(&0) { Err(bytes) } else { String::from_utf8(bytes).map_err(|e| e.into_bytes()) };
        match text {
            Ok(text) => {
                let text = match scrub.scrub(&text) {
                    Some(clean) => {
                        redacted.push(if is_main { SKILL_FILE.into() } else { rel.clone() });
                        clean
                    }
                    None => text,
                };
                if is_main {
                    skill_md = Some(text);
                } else {
                    files.push(BackupFile { path: rel, encoding: Encoding::Utf8, content: text });
                }
            }
            Err(bytes) => {
                // 바이너리는 고쳐 쓸 수 없어서, 비밀값이나 경로가 보이면 통째로 빼요 (NUL을 지워서 UTF-16 글도 봐요).
                let visible: Vec<u8> = bytes.iter().copied().filter(|b| *b != 0).collect();
                if is_main || scrub.scrub(&String::from_utf8_lossy(&visible)).is_some() {
                    omitted.push(rel);
                } else {
                    files.push(BackupFile { path: rel, encoding: Encoding::Base64, content: STANDARD.encode(bytes) });
                }
            }
        }
    }
    let Some(skill_md) = skill_md else {
        return Err(tr!("{slug}: 읽을 수 있는 SKILL.md가 없어요", "{slug}: there is no readable SKILL.md"));
    };
    let p = skill::parse(&skill_md);
    let meta = lib.meta().skills.remove(slug).unwrap_or_default();
    let mut out = BackupSkill {
        name: if p.name.is_empty() { slug.into() } else { p.name },
        description: p.description,
        tags: meta.tags.into_iter().map(|t| scrub.scrub(&t).unwrap_or(t)).collect(),
        favorite: meta.favorite,
        slug: slug.into(),
        skill_md,
        files,
        redacted,
        omitted,
        sha256: String::new(),
    };
    out.sha256 = out.checksum();
    Ok(out)
}

/// 고른 스킬로 백업을 만들어요. 읽지 못한 스킬은 빼고 이유를 돌려줘요.
pub fn export(lib: &Library, slugs: &[String], scrub: &Scrubber, now_ms: u64) -> Result<(Backup, Vec<String>), String> {
    let (mut skills, mut errors) = (Vec::new(), Vec::new());
    for slug in slugs {
        match export_skill(lib, slug, scrub) {
            Ok(s) => skills.push(s),
            Err(e) => errors.push(e),
        }
    }
    if skills.is_empty() {
        return Err(errors.into_iter().next().unwrap_or_else(|| tr!("내보낼 스킬을 골라 주세요", "Pick at least one skill to export")));
    }
    Ok((Backup { format: FORMAT.into(), version: VERSION, exported_at: iso_utc(now_ms), skills }, errors))
}

/// 백업을 파일로 써요. 다 쓴 다음 이름을 바꿔서, 중간에 실패해도 원래 파일이 남아요. 파일 크기를 돌려줘요.
pub fn write(backup: &Backup, out: &Path) -> Result<u64, String> {
    let error = |e: std::io::Error| tr!("백업을 저장하지 못했어요 — {e}", "Could not save the backup — {e}");
    let json = serde_json::to_vec_pretty(backup).map_err(|e| error(e.into()))?;
    if json.len() as u64 > MAX_BYTES {
        return Err(tr!("백업이 너무 커요 (100MB까지) — 스킬을 나눠서 내보내 주세요", "The backup is too large (100 MB max) — export fewer skills at a time"));
    }
    let tmp = out.with_extension("json.tmp");
    let saved = fs::write(&tmp, &json).and_then(|()| fs::rename(&tmp, out));
    if let Err(e) = saved {
        let _ = fs::remove_file(&tmp);
        return Err(error(e));
    }
    Ok(json.len() as u64)
}

// ───────────────────────── 읽기 ─────────────────────────

/// 백업 파일을 읽고 형식·버전·체크섬·경로를 모두 검사해요. 하나라도 어긋나면 아무것도 돌려주지 않아요.
pub fn read(path: &Path) -> Result<Backup, String> {
    let error = |e: std::io::Error| tr!("파일을 읽지 못했어요 — {e}", "Could not read the file — {e}");
    if fs::metadata(path).map_err(error)?.len() > MAX_BYTES {
        return Err(tr!("백업 파일이 너무 커요 (100MB까지)", "The backup file is too large (100 MB max)"));
    }
    parse(&fs::read(path).map_err(error)?)
}

pub fn parse(bytes: &[u8]) -> Result<Backup, String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let v: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| tr!("JSON이 깨졌거나 JSON 파일이 아니에요 — {e}", "The JSON is damaged, or this is not a JSON file — {e}"))?;
    if v.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(tr!("Skills Library 백업 파일이 아니에요", "This is not a Skills Library backup file"));
    }
    let version = v.get("version").cloned().unwrap_or_default();
    if version.as_u64() != Some(VERSION.into()) {
        return Err(tr!(
            "지원하지 않는 백업 버전이에요 ({version}) — 이 앱은 버전 {VERSION}만 읽을 수 있어요. 앱을 업데이트해 보세요",
            "Unsupported backup version ({version}) — this app reads version {VERSION}. Try updating the app"
        ));
    }
    let backup: Backup =
        serde_json::from_value(v).map_err(|e| tr!("백업 파일의 구조가 올바르지 않아요 — {e}", "The backup file has an invalid structure — {e}"))?;
    if backup.skills.is_empty() {
        return Err(tr!("백업에 스킬이 없어요", "The backup has no skills"));
    }
    let mut seen = BTreeSet::new();
    for s in &backup.skills {
        let slug = &s.slug;
        if s.checksum() != s.sha256.to_ascii_lowercase() {
            return Err(tr!(
                "{slug}: 체크섬이 맞지 않아요 — 파일이 손상됐거나 내보낸 뒤에 바뀌었어요. 아무것도 가져오지 않았어요",
                "{slug}: checksum mismatch — the file is damaged or was changed after export. Nothing was imported"
            ));
        }
        Library::check_slug(slug)?;
        if !seen.insert(slug.to_lowercase()) {
            return Err(tr!("백업에 같은 스킬이 두 번 들어 있어요 — {slug}", "The backup lists the same skill twice — {slug}"));
        }
        check_files(s)?;
    }
    Ok(backup)
}

fn check_files(s: &BackupSkill) -> Result<(), String> {
    let slug = &s.slug;
    if s.files.len() >= fsutil::MAX_FILES {
        return Err(tr!("{slug}: 파일이 너무 많아요", "{slug}: too many files"));
    }
    let mut seen = BTreeSet::new();
    for f in &s.files {
        let path = &f.path;
        // 무시 목록에 드는 이름은 보안 검사도 건너뛰니까 받지 않아요. SKILL.md는 `skillMd`에만 있어야 해요.
        let ok = safe_rel(path)
            && !path.contains('\\')
            && !path.chars().any(char::is_control)
            && !path.split('/').any(fsutil::is_ignored)
            && !path.eq_ignore_ascii_case(SKILL_FILE)
            && seen.insert(path);
        if !ok {
            return Err(tr!("{slug}: 백업 안의 파일 경로가 올바르지 않아요 — {path}", "{slug}: invalid file path in the backup — {path}"));
        }
    }
    Ok(())
}

/// 스킬 하나를 빈 폴더 `dir`에 풀어요. 라이브러리가 아니라 검사할 임시 폴더에 써요.
pub fn unpack(s: &BackupSkill, dir: &Path) -> Result<(), String> {
    let slug = &s.slug;
    check_files(s)?;
    let error = |e: std::io::Error| tr!("{slug}: 백업을 풀지 못했어요 — {e}", "{slug}: could not unpack the backup — {e}");
    fs::create_dir_all(dir).map_err(error)?;
    fs::write(dir.join(SKILL_FILE), &s.skill_md).map_err(error)?;
    for f in &s.files {
        let bytes = match f.encoding {
            Encoding::Utf8 => f.content.as_bytes().to_vec(),
            Encoding::Base64 => STANDARD.decode(&f.content).map_err(|e| error(std::io::Error::other(e)))?,
        };
        let out = join_rel(dir, &f.path);
        if let Some(p) = out.parent() {
            fs::create_dir_all(p).map_err(error)?;
        }
        // 대소문자만 다른 이름이 서로 덮어쓰지 않게 새 파일로만 만들어요.
        fs::File::create_new(&out).and_then(|mut w| w.write_all(&bytes)).map_err(error)?;
    }
    Ok(())
}

// ───────────────────────── 충돌·되돌리기 ─────────────────────────

/// 백업의 스킬마다 겹치는 라이브러리 스킬(폴더 이름 또는 name이 같은 것)을 찾아요.
/// 폴더 이름이 같은 짝을 먼저 정하고, 라이브러리 스킬 하나는 한 번만 짝지어요 — 덮어쓰기 둘이 같은 곳에 겹치지 않게요.
pub fn conflicts(lib: &Library, skills: &[BackupSkill]) -> Vec<Option<String>> {
    let mut free: Vec<(String, String)> =
        lib.slugs().into_iter().map(|s| (library::read_skill_dir(&lib.path(&s)).0.name, s)).collect();
    let mut out = vec![None; skills.len()];
    for by_name in [false, true] {
        for (s, hit) in skills.iter().zip(&mut out).filter(|(_, hit)| hit.is_none()) {
            let name = skill::parse(&s.skill_md).name;
            let found = free.iter().position(|(n, slug)| {
                if by_name {
                    !name.is_empty() && (*n == name || *slug == name)
                } else {
                    slug.eq_ignore_ascii_case(&s.slug) || *slug == skill::slugify(&s.slug)
                }
            });
            *hit = found.map(|i| free.swap_remove(i).1);
        }
    }
    out
}

/// 겹치는 스킬을 어떻게 할지.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Skip,
    Overwrite,
    /// 새 이름의 사본으로 넣어요. 겹치는 스킬이 없으면 그냥 넣는 것과 같아요.
    Copy,
}

/// 되돌릴 자리와 부가 정보.
#[derive(Debug, Clone)]
pub struct Entry {
    pub slug: String,
    pub existing: Option<String>,
    pub tags: Vec<String>,
    pub favorite: bool,
}

/// 검사를 마친 폴더 `dir`을 라이브러리에 넣고 이름을 돌려줘요. `overwrite`가 아니면 겹치는 스킬을 두고 사본으로 넣어요.
/// 덮어쓰는 스킬의 예전 내용은 휴지통 폴더에 백업해요.
pub fn restore(lib: &Library, dir: &Path, entry: &Entry, overwrite: bool, trash: &Path) -> Result<String, String> {
    let slug = match &entry.existing {
        Some(existing) if overwrite => {
            lib.replace_from(existing, dir, trash)?;
            existing.clone()
        }
        _ => {
            let slug = lib.import_dir(dir, Some(&entry.slug))?;
            if entry.existing.is_some() {
                // 복제와 같이 name도 새 이름으로 맞춰요. 같은 name이 둘이면 에이전트가 구분하지 못해요.
                let file = lib.path(&slug).join(SKILL_FILE);
                let raw = fs::read_to_string(&file).unwrap_or_default();
                if let Ok(out) = skill::with_fields(&raw, &slug, &skill::parse(&raw).description, None) {
                    fs::write(&file, out).map_err(|e| tr!("SKILL.md를 쓰지 못했어요 — {e}", "Could not write SKILL.md — {e}"))?;
                }
            }
            slug
        }
    };
    lib.set_meta(&slug, Some(entry.tags.clone()), Some(entry.favorite))?;
    Ok(slug)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;
    use crate::health::transcripts::parse_rfc3339_ms;

    fn md(name: &str, body: &str) -> String {
        format!("---\nname: {name}\ndescription: 테스트용 스킬이에요. 테스트할 때 써요.\n---\n{body}\n")
    }

    fn scrubber() -> Scrubber {
        Scrubber::new(Path::new("/home/me"), Path::new("/mnt/work/skills"))
    }

    fn export_all(lib: &Library) -> Backup {
        let (b, errors) = export(lib, &lib.slugs(), &scrubber(), 1_700_000_000_000).unwrap();
        assert!(errors.is_empty(), "{errors:?}");
        b
    }

    fn json(b: &Backup) -> Vec<u8> {
        serde_json::to_vec_pretty(b).unwrap()
    }

    /// 체크섬까지 다시 맞춘, 일부러 만든 파일.
    fn forged(mut b: Backup, f: impl FnOnce(&mut BackupSkill)) -> Vec<u8> {
        f(&mut b.skills[0]);
        b.skills[0].sha256 = b.skills[0].checksum();
        json(&b)
    }

    fn one(t: &TestDir) -> Backup {
        t.write("lib/a/SKILL.md", &md("a", "본문"));
        t.write("lib/a/ref/x.md", "x");
        export_all(&Library::new(t.path().join("lib")))
    }

    #[test]
    fn roundtrip_restores_the_same_content_and_meta() {
        let t = TestDir::new("backup-rt");
        t.write("lib/a/SKILL.md", &md("a", "본문\r\n둘째 줄"));
        t.write("lib/a/scripts/run.py", "print(1)\n");
        t.write("lib/b/SKILL.md", &md("b", "b"));
        fs::write(t.path().join("lib/a/logo.png"), [0x89, b'P', 0, 0xff, 1]).unwrap();
        let lib = Library::new(t.path().join("lib"));
        lib.set_meta("a", Some(vec!["문서".into(), "pdf".into()]), Some(true)).unwrap();

        let file = t.path().join("backup.json");
        let made = export_all(&lib);
        assert_eq!(write(&made, &file).unwrap(), fs::metadata(&file).unwrap().len());
        let b = read(&file).unwrap();
        assert_eq!(b, made);
        assert_eq!((b.format.as_str(), b.version, b.exported_at.as_str()), (FORMAT, 1, "2023-11-14T22:13:20Z"));
        assert!(b.skills.iter().all(|s| s.redacted.is_empty() && s.omitted.is_empty() && s.sha256.len() == 64));

        let new = Library::new(t.path().join("new"));
        for (s, hit) in b.skills.iter().zip(conflicts(&new, &b.skills)) {
            assert_eq!(hit, None);
            let dir = t.path().join("stage").join(&s.slug);
            unpack(s, &dir).unwrap();
            let e = Entry { slug: s.slug.clone(), existing: hit, tags: s.tags.clone(), favorite: s.favorite };
            assert_eq!(restore(&new, &dir, &e, false, &t.path().join("trash")).unwrap(), s.slug);
        }
        assert_eq!(new.slugs(), ["a", "b"]);
        for s in ["a", "b"] {
            assert_eq!(fsutil::hash_dir(&new.path(s)).unwrap(), fsutil::hash_dir(&lib.path(s)).unwrap());
        }
        let m = new.meta().skills["a"].clone();
        assert_eq!((m.tags.len(), m.favorite), (2, true));
    }

    #[test]
    fn json_has_the_documented_shape() {
        let t = TestDir::new("backup-shape");
        let v: serde_json::Value = serde_json::from_slice(&json(&one(&t))).unwrap();
        assert_eq!(v["format"], "skills-library-backup");
        assert_eq!(v["version"], 1);
        let s = &v["skills"][0];
        for key in ["slug", "name", "description", "tags", "favorite", "skillMd", "files", "sha256"] {
            assert!(!s[key].is_null(), "{key}");
        }
        assert_eq!(s["files"][0], serde_json::json!({ "path": "ref/x.md", "encoding": "utf-8", "content": "x" }));
        // 적어 둔 방법 그대로 체크섬이 나와야 해요: sha256을 뺀 공백 없는 JSON.
        let mut bare = one(&t).skills[0].clone();
        bare.sha256.clear();
        let compact = serde_json::to_string(&bare).unwrap();
        assert!(compact.starts_with(r#"{"slug":"a","name":"a","#) && !compact.contains("sha256"));
        assert_eq!(s["sha256"], Sha256::digest(compact).iter().map(|b| format!("{b:02x}")).collect::<String>());
    }

    #[test]
    fn rejects_what_is_not_a_supported_backup() {
        let t = TestDir::new("backup-bad");
        let good = json(&one(&t));
        assert!(parse(&good).is_ok());
        assert!(parse(&good[..good.len() / 2]).unwrap_err().contains("JSON"));
        assert!(parse(b"").is_err());
        assert!(parse(b"[]").is_err());
        assert!(parse(br#"{"format":"other","version":1,"skills":[]}"#).unwrap_err().contains("Skills Library"));
        for v in ["2", "0", "-1", "\"1\"", "null"] {
            let raw = format!(r#"{{"format":"{FORMAT}","version":{v},"exportedAt":"x","skills":[]}}"#);
            assert!(parse(raw.as_bytes()).unwrap_err().contains(&format!("({v})")), "{v}");
        }
        for body in [r#""exportedAt":"x","skills":[]"#, r#""exportedAt":"x","skills":[{"slug":"a"}]"#, r#""skills":3"#] {
            assert!(parse(format!(r#"{{"format":"{FORMAT}","version":1,{body}}}"#).as_bytes()).is_err(), "{body}");
        }
    }

    #[test]
    fn checksum_covers_every_field() {
        let t = TestDir::new("backup-sum");
        let good = one(&t);
        let edits: [fn(&mut BackupSkill); 6] = [
            |s| s.skill_md.push('!'),
            |s| s.files[0].content.push('!'),
            |s| s.files[0].path = "y.md".into(),
            |s| s.slug = "b".into(),
            |s| s.tags.push("t".into()),
            |s| s.sha256.clear(),
        ];
        for (i, edit) in edits.iter().enumerate() {
            let mut b = good.clone();
            edit(&mut b.skills[0]);
            let e = parse(&json(&b)).unwrap_err();
            assert!(e.contains("체크섬") || e.contains("checksum"), "{i}: {e}");
        }
    }

    #[test]
    fn rejects_unsafe_names_even_with_a_valid_checksum() {
        let t = TestDir::new("backup-path");
        let good = one(&t);
        for p in ["../evil", "/etc/passwd", "C:/x", "a\\b", "a/../b", "skill.md", "SKILL.md", ".git/config", "node_modules/x.js", ""] {
            assert!(parse(&forged(good.clone(), |s| s.files[0].path = p.into())).is_err(), "{p}");
        }
        for p in ["../evil", "a/b", ".hidden", "_archive", ""] {
            assert!(parse(&forged(good.clone(), |s| s.slug = p.into())).is_err(), "{p}");
        }
        let dup = forged(good.clone(), |s| s.files.push(s.files[0].clone()));
        assert!(parse(&dup).is_err());
        let mut twice = good;
        twice.skills.push(twice.skills[0].clone());
        assert!(parse(&json(&twice)).is_err());
    }

    // 아래 토큰은 모양만 흉내 낸 가짜예요. 저장소 검사기에 걸리지 않게 이어 붙여요.
    #[test]
    fn secrets_and_machine_paths_are_not_exported() {
        let t = TestDir::new("backup-secret");
        let gh = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
        let ant = format!("sk-ant-{}", "x9Y8z7-W6v5".repeat(3));
        let pem = format!("-----BEGIN {0}-----\nMIIabc123\nMIIdef456xyz789\n-----END {0}-----", "RSA PRIVATE KEY");
        t.write("lib/a/SKILL.md", &md("a", &format!("토큰 {gh}\ncd /home/me/work && ls /home/menu\n{pem}\nopen /mnt/work/skills/a")));
        t.write("lib/a/run.sh", &format!("export API_KEY={ant}\nPASSWORD=\"hunter2hunter2\"\ncurl postgres://u:s3cr3tpw@db/x\n"));
        t.write("lib/a/clean.md", "api_key = \"your-api-key-1234\"\ntoken: ${GITHUB_TOKEN_V2}\nmax_tokens: 4096\nkey = os.environ['API_KEY']\n");
        t.write("lib/a/.env", "X=1");
        t.write("lib/a/.env.example", "X=");
        t.write("lib/a/keys/id_ed25519", "k");
        fs::write(t.path().join("lib/a/app.bin"), format!("\0\u{1}{gh}").as_bytes().iter().copied().chain([0xff]).collect::<Vec<_>>()).unwrap();
        let utf16: Vec<u8> = format!("t={gh}").encode_utf16().flat_map(u16::to_le_bytes).collect();
        fs::write(t.path().join("lib/a/utf16.ini"), utf16).unwrap();
        let b = export_all(&Library::new(t.path().join("lib")));
        let raw = String::from_utf8(json(&b)).unwrap();
        for bad in [gh.as_str(), ant.as_str(), "MIIdef456", "hunter2", "s3cr3tpw", "/home/me/", "/mnt/work", &t.path().to_string_lossy()] {
            assert!(!raw.contains(bad), "{bad}");
        }
        let s = &b.skills[0];
        assert!(s.skill_md.contains("cd ~/work && ls /home/menu"), "{}", s.skill_md);
        assert!(s.skill_md.contains("open [library]/a"));
        assert_eq!(s.redacted, ["SKILL.md", "run.sh"]);
        assert_eq!(s.omitted, [".env", "app.bin", "keys/id_ed25519", "utf16.ini"]);
        let paths: Vec<_> = s.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, [".env.example", "clean.md", "run.sh"]);
        assert!(parse(raw.as_bytes()).is_ok());
    }

    #[test]
    fn windows_home_is_scrubbed_in_every_spelling() {
        let s = Scrubber::new(Path::new("C:\\Users\\Me"), Path::new("D:\\lib"));
        let out = s.scrub("c:\\users\\me\\x C:/Users/Me/y \"C:\\\\Users\\\\Me\\\\z\" d:\\lib\\a").unwrap();
        assert_eq!(out, "~\\x ~/y \"~\\\\z\" [library]\\a");
        assert_eq!(s.scrub("plain"), None);
    }

    #[cfg(unix)]
    #[test]
    fn links_out_of_the_skill_are_not_followed() {
        let t = TestDir::new("backup-link");
        t.write("lib/a/SKILL.md", &md("a", "x"));
        let outside = t.write("outside.txt", "private notes");
        std::os::unix::fs::symlink(outside, t.path().join("lib/a/notes.txt")).unwrap();
        let b = export_all(&Library::new(t.path().join("lib")));
        assert_eq!(b.skills[0].omitted, ["notes.txt"]);
        assert!(!String::from_utf8(json(&b)).unwrap().contains("private notes"));
    }

    #[test]
    fn conflicts_match_slug_first_then_name_and_only_once() {
        let t = TestDir::new("backup-hit");
        t.write("src/a/SKILL.md", &md("a", "new"));
        t.write("src/b/SKILL.md", &md("b", "new"));
        t.write("src/c/SKILL.md", &md("c", "new"));
        let skills = export_all(&Library::new(t.path().join("src"))).skills;
        // 폴더 a의 name이 b예요 — a가 폴더 이름으로 먼저 짝이 되고, b는 겹칠 게 남지 않아요.
        t.write("lib/a/SKILL.md", &md("b", "old"));
        t.write("lib/other/SKILL.md", &md("c", "old"));
        let hits = conflicts(&Library::new(t.path().join("lib")), &skills);
        assert_eq!(hits, [Some("a".to_string()), None, Some("other".to_string())]);
    }

    #[test]
    fn restore_copies_or_overwrites_with_a_backup() {
        let t = TestDir::new("backup-mode");
        t.write("lib/a/SKILL.md", &md("a", "old"));
        t.write("lib/a/old.md", "old");
        t.write("stage/SKILL.md", &md("a", "new"));
        let lib = Library::new(t.path().join("lib"));
        let (stage, trash) = (t.path().join("stage"), t.path().join("trash"));
        let e = Entry { slug: "a".into(), existing: Some("a".into()), tags: vec!["t".into()], favorite: true };

        assert_eq!(restore(&lib, &stage, &e, false, &trash).unwrap(), "a-2");
        assert_eq!(lib.detail("a-2").unwrap().name, "a-2");
        assert!(lib.detail("a").unwrap().body.contains("old"));

        assert_eq!(restore(&lib, &stage, &e, true, &trash).unwrap(), "a");
        assert!(lib.detail("a").unwrap().body.contains("new"));
        assert!(!lib.path("a").join("old.md").exists());
        assert_eq!(lib.meta().skills["a"].tags, ["t"]);
        let bak = fs::read_dir(&trash).unwrap().flatten().next().unwrap().path().join("a/old.md");
        assert!(bak.is_file(), "덮어쓴 내용은 휴지통 폴더에 남아요");
    }

    #[test]
    fn iso_utc_matches_the_parser() {
        for ms in [0, 951_782_400_000, 1_709_164_799_000, 1_735_689_599_000, 4_102_444_800_000] {
            assert_eq!(parse_rfc3339_ms(&iso_utc(ms)), Some(ms), "{}", iso_utc(ms));
        }
    }
}
