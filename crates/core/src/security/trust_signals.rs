//! 엔진 6: 신뢰 신호 (원본 `engines/trust-signals.ts`).
//! GitHub / npm / PyPI의 평판 정보예요. 악의를 증명하지는 못해서,
//! 모든 룰이 medium을 넘지 않고 이 엔진 혼자서는 CAUTION까지만 올릴 수 있어요.

use super::text::{utf16_len, utf16_slice};
use super::{Category, Engine, GitHubMeta, Match, RegistryMeta, Rule, ScanContext, Severity};
use std::sync::LazyLock;

const DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

// 기준값은 한곳에서 고치고 시험할 수 있게 데이터로 둬요.
const REPO_VERY_NEW_DAYS: f64 = 14.0;
const REPO_NEW_DAYS: f64 = 90.0;
const LOW_STARS: u64 = 5;
const FEW_COMMITS: u64 = 5;
const STALE_DAYS: f64 = 730.0;
const OWNER_NEW_DAYS: f64 = 30.0;
const PACKAGE_VERY_NEW_DAYS: f64 = 14.0;
const PACKAGE_NEW_DAYS: f64 = 90.0;
const FRESH_RELEASE_HOURS: f64 = 72.0;
const FEW_VERSIONS: u64 = 2;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// ISO 8601 시각(`2024-01-02T03:04:05Z`, `…+09:00`, `2024-01-02`)을 epoch ms로.
/// GitHub·레지스트리가 주는 꼴만 읽어요. 시간대 표시가 없으면 UTC로 봐요.
pub fn parse_iso_ms(iso: &str) -> Option<i64> {
    let s = iso.trim();
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from + len)?;
        part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok()).flatten()
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let mut ms = days_from_civil(y, mo, d) * 86_400_000;
    if b.len() == 10 {
        return Some(ms);
    }
    if !matches!(b[10], b'T' | b't' | b' ') || b.len() < 16 || b[13] != b':' {
        return None;
    }
    let (h, mi) = (num(11, 2)?, num(14, 2)?);
    if h > 24 || mi > 59 {
        return None;
    }
    ms += h * 3_600_000 + mi * 60_000;
    let mut i = 16;
    if b.get(i) == Some(&b':') {
        let sec = num(i + 1, 2)?;
        if sec > 59 {
            return None;
        }
        ms += sec * 1000;
        i += 3;
        if b.get(i) == Some(&b'.') {
            let start = i + 1;
            let mut end = start;
            while b.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end == start {
                return None;
            }
            let frac = format!("{:0<3}", &s[start..end.min(start + 3)]);
            ms += frac.parse::<i64>().ok()?;
            i = end;
        }
    }
    match b.get(i) {
        None => Some(ms),
        Some(b'Z' | b'z') if i + 1 == b.len() => Some(ms),
        Some(sign @ (b'+' | b'-')) => {
            let rest = &s[i + 1..];
            let (oh, om) = match rest.len() {
                5 if rest.as_bytes()[2] == b':' => (num(i + 1, 2)?, num(i + 4, 2)?),
                4 => (num(i + 1, 2)?, num(i + 3, 2)?),
                _ => return None,
            };
            let offset = (oh * 60 + om) * 60_000;
            Some(if *sign == b'+' { ms - offset } else { ms + offset })
        }
        _ => None,
    }
}

fn age_days(iso: Option<&str>, now_ms: i64) -> Option<f64> {
    let t = parse_iso_ms(iso?)?;
    Some(((now_ms - t) as f64 / DAY).max(0.0))
}

fn days(n: f64) -> String {
    format!("{} day(s)", n.floor() as i64)
}

fn finding(snippet: String, detail: String) -> Vec<Match> {
    vec![Match { snippet: Some(snippet), detail: Some(detail), ..Match::default() }]
}

fn graded(severity: Severity, snippet: String, detail: String) -> Vec<Match> {
    vec![Match { severity: Some(severity), snippet: Some(snippet), detail: Some(detail), ..Match::default() }]
}

fn gh(ctx: &ScanContext, f: impl Fn(&GitHubMeta, i64) -> Vec<Match>) -> Vec<Match> {
    ctx.github.map(|g| f(g, ctx.now_ms)).unwrap_or_default()
}

fn reg(ctx: &ScanContext, f: impl Fn(&RegistryMeta, i64) -> Vec<Match>) -> Vec<Match> {
    ctx.registry.map(|r| f(r, ctx.now_ms)).unwrap_or_default()
}

fn very_new_repo(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, now| {
        let Some(age) = age_days(g.created_at.as_deref(), now).filter(|a| *a < REPO_NEW_DAYS) else {
            return Vec::new();
        };
        let severity = if age < REPO_VERY_NEW_DAYS { Severity::Medium } else { Severity::Low };
        graded(
            severity,
            format!("created_at: {}", g.created_at.as_deref().unwrap_or("")),
            format!("Repository is {} old.", days(age)),
        )
    })
}

fn few_stars(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, _| match g.stars {
        Some(n) if n < LOW_STARS => {
            finding(format!("stargazers_count: {n}"), format!("Repository has {n} star(s)."))
        }
        _ => Vec::new(),
    })
}

fn few_commits(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, _| match g.commit_count {
        Some(n) if n < FEW_COMMITS => finding(format!("commits: {n}"), format!("Repository has {n} commit(s).")),
        _ => Vec::new(),
    })
}

fn no_license(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, _| match g.license {
        Some(None) => finding("license: none".to_string(), "No license detected.".to_string()),
        _ => Vec::new(),
    })
}

fn archived(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, _| {
        let (arch, dis) = (g.archived.unwrap_or(false), g.disabled.unwrap_or(false));
        if !arch && !dis {
            return Vec::new();
        }
        finding(
            format!("archived: {arch}, disabled: {dis}"),
            if dis { "Repository is disabled." } else { "Repository is archived." }.to_string(),
        )
    })
}

fn fork(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, _| {
        if !g.is_fork.unwrap_or(false) {
            return Vec::new();
        }
        finding("fork: true".to_string(), format!("Forks of this fork: {}.", g.forks.unwrap_or(0)))
    })
}

fn new_owner(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, now| match age_days(g.owner_created_at.as_deref(), now) {
        Some(age) if age < OWNER_NEW_DAYS => finding(
            format!("owner created_at: {}", g.owner_created_at.as_deref().unwrap_or("")),
            format!("Owner account is {} old.", days(age)),
        ),
        _ => Vec::new(),
    })
}

fn unmaintained(ctx: &ScanContext) -> Vec<Match> {
    gh(ctx, |g, now| match age_days(g.pushed_at.as_deref(), now) {
        Some(age) if age > STALE_DAYS => finding(
            format!("pushed_at: {}", g.pushed_at.as_deref().unwrap_or("")),
            format!("Last push was {} ago.", days(age)),
        ),
        _ => Vec::new(),
    })
}

fn very_new_package(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, now| {
        let Some(age) = age_days(r.created_at.as_deref(), now).filter(|a| *a < PACKAGE_NEW_DAYS) else {
            return Vec::new();
        };
        let severity = if age < PACKAGE_VERY_NEW_DAYS { Severity::Medium } else { Severity::Low };
        graded(
            severity,
            format!("first published: {}", r.created_at.as_deref().unwrap_or("")),
            format!("Package is {} old.", days(age)),
        )
    })
}

fn fresh_release(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, now| {
        let Some(age) = age_days(r.latest_published_at.as_deref(), now) else { return Vec::new() };
        let first = age_days(r.created_at.as_deref(), now);
        // 갓 나온 패키지는 TS-101이 이미 다뤄요.
        if age * 24.0 >= FRESH_RELEASE_HOURS || first.is_some_and(|f| f < PACKAGE_NEW_DAYS) {
            return Vec::new();
        }
        finding(
            format!(
                "{} published: {}",
                r.version.as_deref().unwrap_or("latest"),
                r.latest_published_at.as_deref().unwrap_or("")
            ),
            format!("Release is {} hour(s) old.", (age * 24.0).floor() as i64),
        )
    })
}

fn few_versions(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, _| match r.version_count {
        Some(n) if n <= FEW_VERSIONS => finding(format!("versions: {n}"), format!("Only {n} version(s) published.")),
        _ => Vec::new(),
    })
}

fn no_repository(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, _| match r.repository {
        Some(None) => {
            finding("repository: none".to_string(), "No repository URL in registry metadata.".to_string())
        }
        _ => Vec::new(),
    })
}

fn deprecated(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, _| {
        let notice = r.deprecated.as_deref().filter(|d| !d.is_empty());
        let yanked = r.yanked.unwrap_or(false);
        if notice.is_none() && !yanked {
            return Vec::new();
        }
        let snippet = match notice {
            Some(d) if utf16_len(d) > 140 => format!("deprecated: {}", utf16_slice(d, 0, 140)),
            Some(d) => format!("deprecated: {d}"),
            None => "yanked: true".to_string(),
        };
        finding(snippet, if yanked { "Release was yanked." } else { "Release is deprecated." }.to_string())
    })
}

fn maintainers(ctx: &ScanContext) -> Vec<Match> {
    reg(ctx, |r, _| match r.maintainers.as_deref() {
        Some([]) => {
            graded(Severity::Low, "maintainers: none".to_string(), "Registry lists no maintainers.".to_string())
        }
        Some([only]) => finding(format!("maintainers: {only}"), "Single maintainer.".to_string()),
        _ => Vec::new(),
    })
}

fn skip(ctx: &ScanContext) -> Option<String> {
    if ctx.github.is_some() || ctx.registry.is_some() {
        None
    } else {
        Some("no GitHub / registry metadata available (local or offline scan)".to_string())
    }
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    type Check = fn(&ScanContext) -> Vec<Match>;
    let rules: [(&str, Check); 14] = [
        ("TS-001", very_new_repo),
        ("TS-002", few_stars),
        ("TS-003", few_commits),
        ("TS-004", no_license),
        ("TS-005", archived),
        ("TS-006", fork),
        ("TS-007", new_owner),
        ("TS-008", unmaintained),
        ("TS-101", very_new_package),
        ("TS-102", fresh_release),
        ("TS-103", few_versions),
        ("TS-104", no_repository),
        ("TS-105", deprecated),
        ("TS-106", maintainers),
    ];
    rules.into_iter().map(|(id, check)| Rule { check_project: Some(check), ..Rule::new(id) }).collect()
});

pub fn engine() -> Engine {
    Engine { id: Category::TrustSignals, title: "Trust signals", rules: &RULES, skip: Some(skip), run: None }
}
