//! 스킬 건강 리포트: "이 스킬, 값어치 있나?"를 숫자로 답해요.
//!
//! - [`context_cost`] — 스킬이 매 세션 차지하는 컨텍스트 고정비 (추정), 비대한 description 압축 제안
//! - [`transcripts`] — 로컬 에이전트 로그에서 실제 발동 횟수 읽기 (지금은 Claude Code)
//! - [`archive`] — 안 쓰는 스킬을 되돌릴 수 있게 치워 두기
//! - [`experiment`] — 스킬 on/off A/B 비교용 실행 기록 스키마 (구조만)
//!
//! 이 모듈은 위 조각들을 스냅샷과 합쳐서 화면에 보낼 [`HealthReport`]를 만들어요.
//!
//! # 오래 안 쓴 스킬 판단 (보수적으로)
//!
//! 아래가 **모두** 맞아야 해요. 코드에서는 `Dead`라고 부르지만, 화면에는 "오래 안 씀"으로 보여줘요.
//! 안 쓰였다는 기록일 뿐 스킬에 문제가 있다는 뜻은 아니에요.
//!
//! 1. 켜진 설치 위치에 설치돼 있어요 (설치 안 된 스킬은 고정비가 없으니 대상이 아니에요).
//! 2. 로그를 읽을 수 있어요. 없거나 못 읽으면 **측정 안 됨** — 0회와 달라요.
//! 3. 로그가 있는 에이전트(지금은 Claude Code)의 설치 위치에 설치돼 있어요.
//!    Codex에만 설치된 스킬은 Claude Code 로그에 안 나오는 게 당연하니까 측정 안 됨이에요.
//! 4. 남아 있는 로그가 [`MIN_COVERAGE_DAYS`]일치 이상이에요.
//! 5. 기준 기간(`dead_after_days`, 기본 30일) 동안 0회 발동했어요.
//! 6. 기준 기간보다 오래된 스킬이에요 (갓 만들었거나 갓 설치·수정한 스킬은 **아직 판단 안 함**).
//!
//! 판단은 [`judge`] 한 곳에서 하고, 왜 그렇게 봤는지를 실제 값·기준과 함께 [`Reason`] 목록으로 돌려줘요.
//!
//! 절약 가능 토큰 = 오래 안 쓴 스킬들의 고정비 합 (추정).

pub mod archive;
pub mod context_cost;
pub mod experiment;
pub mod transcripts;

use crate::settings;
use crate::snapshot::Snapshot;
use crate::sync::{Manifest, Status};
use crate::targets::{self, Agent, Env};
use archive::ArchivedSkill;
use context_cost::{Cost, Suggestion};
use serde::Serialize;
use transcripts::{LogStatus, Usage, DAY_MS};

/// 발동 횟수를 세는 두 기간(일).
pub const WINDOW_SHORT_DAYS: u32 = 30;
pub const WINDOW_LONG_DAYS: u32 = 90;
/// 남아 있는 로그가 이보다 짧으면 오래 안 쓴 스킬을 판단하지 않아요.
pub const MIN_COVERAGE_DAYS: u32 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// description이 이 글자 수를 넘으면 압축 후보
    pub desc_max_chars: usize,
    /// 이 기간(일) 동안 0회면 오래 안 쓴 스킬
    pub dead_after_days: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config::from(&settings::Health::default())
    }
}

impl From<&settings::Health> for Config {
    fn from(h: &settings::Health) -> Self {
        Config { desc_max_chars: h.desc_max_chars as usize, dead_after_days: h.dead_after_days }
    }
}

/// 로그를 며칠 전까지 읽어야 하는지.
pub fn lookback_days(cfg: &Config) -> u32 {
    WINDOW_LONG_DAYS.max(cfg.dead_after_days)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// 기준 기간 안에 발동했어요.
    Active,
    /// 설치돼 있는데 기준 기간 동안 0회예요 → 보관 후보.
    Dead,
    /// 기준 기간보다 새 스킬이라 아직 판단하지 않아요.
    TooNew,
    /// 발동 횟수를 알 수 없어요 ([`Unmeasured`]에 이유).
    Unmeasured,
    /// 어디에도 설치돼 있지 않아요 (고정비 없음).
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unmeasured {
    /// 로그 폴더·파일이 없어요.
    NoLogs,
    /// 로그가 있는데 읽지 못했어요.
    Unreadable,
    /// 로그를 읽는 에이전트(Claude Code)의 설치 위치에는 설치돼 있지 않아요.
    AgentNotMeasured,
    /// 남아 있는 로그가 너무 짧아요.
    ShortLogs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasonCode {
    /// 마지막 발동이 며칠 전인지. `actual`이 없으면 읽은 로그에 발동 기록이 없어요.
    LastUsed,
    /// 기준 기간 동안 발동한 횟수 (`limit`은 기준 기간, 일)
    Uses,
    /// 로그를 읽는 에이전트의 설치 위치 중 설치된 곳 수
    MeasuredInstalls,
    /// 라이브러리에 들어오거나 설치한 지 며칠 됐는지. `actual`이 없으면 시각을 몰라요 (오래된 것으로 봐요).
    Age,
    /// 남아 있는 로그가 며칠치인지. `actual`이 없으면 모르거나 로그가 없어요.
    LogDays,
    /// 켜진 설치 위치 중 설치된 곳 수
    Installs,
    /// 로그가 있는데 읽지 못했어요.
    LogsUnreadable,
}

/// 판단 근거 하나: 무엇을 봤고, 실제 값이 얼마였고, 기준이 얼마였는지.
/// 문장은 화면이 만들어요 (UI 언어를 바꿔도 리포트를 다시 만들 필요가 없게).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    pub code: ReasonCode,
    pub actual: Option<u64>,
    pub limit: Option<u64>,
}

impl Reason {
    fn new(code: ReasonCode, actual: impl Into<Option<u64>>, limit: impl Into<Option<u64>>) -> Self {
        Reason { code, actual: actual.into(), limit: limit.into() }
    }
}

/// 스킬 하나를 판단하는 데 쓰는 사실들. 날짜는 모두 "지금부터 며칠 전"이에요.
#[derive(Debug, Clone, Copy)]
struct Facts {
    /// 켜진 설치 위치 중 설치된 곳
    installs: u64,
    /// 그중 로그가 있는 에이전트의 설치 위치
    measured_installs: u64,
    logs: LogStatus,
    log_days: Option<u32>,
    /// 기준 기간 동안의 발동 횟수
    uses: u32,
    last_used_days: Option<u64>,
    /// 이 스킬을 쓸 수 있게 된 지 며칠 (모르면 `None`)
    age_days: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Judgement {
    verdict: Verdict,
    unmeasured: Option<Unmeasured>,
    reasons: Vec<Reason>,
}

/// 판정과 근거. 첫 근거가 가장 핵심이에요 (카드에는 그것만 보여줘요).
fn judge(f: &Facts, dead_after_days: u32) -> Judgement {
    use ReasonCode::*;
    let limit = dead_after_days as u64;
    let done = |verdict, unmeasured, reasons| Judgement { verdict, unmeasured, reasons };
    let last = Reason::new(LastUsed, f.last_used_days, limit);
    let uses = Reason::new(Uses, f.uses as u64, limit);
    let log_days = Reason::new(LogDays, f.log_days.map(u64::from), MIN_COVERAGE_DAYS as u64);
    let measured = Reason::new(MeasuredInstalls, f.measured_installs, 1);
    let age = Reason::new(Age, f.age_days, limit);

    if f.installs == 0 {
        return done(Verdict::NotInstalled, None, vec![Reason::new(Installs, 0, 1)]);
    }
    match f.logs {
        LogStatus::Unreadable => return done(Verdict::Unmeasured, Some(Unmeasured::Unreadable), vec![Reason::new(LogsUnreadable, None, None)]),
        LogStatus::NoLogs => return done(Verdict::Unmeasured, Some(Unmeasured::NoLogs), vec![log_days]),
        LogStatus::Available => {}
    }
    if f.uses > 0 {
        return done(Verdict::Active, None, vec![last, uses]);
    }
    if f.measured_installs == 0 {
        return done(Verdict::Unmeasured, Some(Unmeasured::AgentNotMeasured), vec![measured]);
    }
    if f.log_days.is_none_or(|d| d < MIN_COVERAGE_DAYS) {
        return done(Verdict::Unmeasured, Some(Unmeasured::ShortLogs), vec![log_days]);
    }
    if f.age_days.is_some_and(|d| d < limit) {
        return done(Verdict::TooNew, None, vec![age]);
    }
    done(Verdict::Dead, None, vec![last, uses, measured, age, log_days])
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillHealth {
    pub slug: String,
    pub name: String,
    pub cost: Cost,
    /// description이 기준 글자 수를 넘어요.
    pub bloated: bool,
    /// 압축 제안 (비대할 때만). 제안일 뿐, 자동으로 고치지 않아요.
    pub suggestion: Option<Suggestion>,
    /// 켜진 설치 위치 중 한 곳 이상에 설치돼 있어요.
    pub installed: bool,
    /// 로그를 읽을 수 있는 에이전트의 설치 위치에 설치돼 있어요.
    pub measured_install: bool,
    /// 최근 30일·90일 발동 횟수. 로그가 없거나, 로그를 읽는 에이전트에 설치돼 있지 않아 알 수 없으면 `null` (0과 달라요).
    pub uses30: Option<u32>,
    pub uses90: Option<u32>,
    /// 마지막 발동 시각 (읽은 기간 안에서). 없으면 `null`.
    pub last_used: Option<u64>,
    pub verdict: Verdict,
    pub unmeasured: Option<Unmeasured>,
    /// 왜 그렇게 판단했는지 (핵심 근거가 먼저)
    pub reasons: Vec<Reason>,
}

/// 설치 위치 하나가 세션마다 싣는 고정비 (그 폴더에 실제로 있는 스킬 기준, 라이브러리에 없는 것 포함).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetCost {
    pub id: String,
    pub name: String,
    pub agent: Agent,
    pub skills: usize,
    pub tokens: u32,
    /// 이 에이전트의 로그를 읽고 있어요.
    pub measured: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub skills: usize,
    pub installed_skills: usize,
    /// 라이브러리 전체 고정비 합
    pub library_tokens: u32,
    /// 설치된 스킬의 고정비 합 — "매 세션 고정비"의 상한이에요 (에이전트마다 설치한 스킬이 다르면 실제는 더 작아요).
    pub installed_tokens: u32,
    /// 라이브러리 스킬의 최근 30일·90일 발동 합. 로그가 없으면 `null`.
    pub uses30: Option<u32>,
    pub uses90: Option<u32>,
    pub dead: usize,
    /// 오래 안 쓴 스킬을 정리하면 아끼는 토큰
    pub dead_tokens: u32,
    pub bloated: usize,
    /// 압축 제안대로 줄이면 아끼는 토큰
    pub bloat_tokens: u32,
    pub archived: usize,
    /// 보관해서 이미 아끼고 있는 토큰
    pub archived_tokens: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    /// false면 발동 횟수는 모두 "측정 안 됨"이에요.
    pub measured: bool,
    pub reason: Option<Unmeasured>,
    /// 읽은 로그 종류 (`claude-code`)
    pub sources: Vec<&'static str>,
    /// 읽은 폴더 (홈 아래는 `~/…`)
    pub roots: Vec<String>,
    pub files: usize,
    pub files_failed: usize,
    pub bad_lines: usize,
    /// 남아 있는 로그 중 가장 이른 시각
    pub earliest: Option<u64>,
    /// 남아 있는 로그가 며칠치인지
    pub coverage_days: Option<u32>,
    /// 오래 안 쓴 스킬을 실제로 판단한 기간 = min(기준 기간, 로그가 남아 있는 기간)
    pub effective_days: Option<u32>,
    /// 로그가 너무 짧아서 오래 안 쓴 스킬을 판단하지 않았어요.
    pub short_logs: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    /// 항상 true: 토큰 수는 추정치예요.
    pub estimated: bool,
    /// 추정식 한 줄
    pub formula: &'static str,
    pub at: u64,
    pub config: Config,
    pub windows: [u32; 2],
    pub totals: Totals,
    pub usage: UsageInfo,
    pub skills: Vec<SkillHealth>,
    pub targets: Vec<TargetCost>,
    pub archived: Vec<ArchivedSkill>,
}

/// 스냅샷·설치 기록·로그 집계·보관 목록을 합쳐 리포트를 만들어요. 파일은 읽지 않아요 (순수 계산).
pub fn build(snap: &Snapshot, man: &Manifest, usage: &Usage, archived: Vec<ArchivedSkill>, cfg: &Config, env: &Env, now: u64) -> HealthReport {
    let measured = usage.measured();
    let ago = |days: u32| now.saturating_sub(days as u64 * DAY_MS);
    let coverage_days = usage.earliest.filter(|_| measured).map(|e| (now.saturating_sub(e) / DAY_MS).min(u32::MAX as u64) as u32);
    let short_logs = measured && coverage_days.is_none_or(|d| d < MIN_COVERAGE_DAYS);
    let supported: Vec<Agent> = transcripts::adapters().iter().map(|a| a.agent()).collect();
    let enabled: Vec<_> = snap.targets.iter().filter(|t| t.enabled).collect();

    let mut totals = Totals { skills: snap.skills.len(), archived: archived.len(), ..Default::default() };
    totals.archived_tokens = archived.iter().map(|a| a.cost.tokens).sum();
    if measured {
        totals.uses30 = Some(0);
        totals.uses90 = Some(0);
    }

    let mut skills = Vec::with_capacity(snap.skills.len());
    for v in &snap.skills {
        let s = &v.skill;
        let cost = context_cost::skill_cost(&s.name, &s.description);
        let suggestion = context_cost::suggest(&s.description, cfg.desc_max_chars);
        let on = |id: &str| v.installs.get(id).is_some_and(|st| *st != Status::NotInstalled);
        let installs = enabled.iter().filter(|t| on(&t.id)).count() as u64;
        let installed = installs > 0;
        let on_agents = |agents: &[Agent]| enabled.iter().filter(|t| agents.contains(&t.agent) && on(&t.id)).count() as u64;
        let measured_install = on_agents(&supported) > 0;
        let measured_installs = on_agents(&usage.agents);

        let names = [s.slug.as_str(), s.name.as_str()];
        // 로그를 읽는 에이전트에 설치돼 있지 않고 로그에 흔적도 없으면, 0회가 아니라 "알 수 없음"이에요.
        let observable = measured && (measured_installs > 0 || usage.count_since(&names, ago(lookback_days(cfg))) > 0);
        let (uses30, uses90, last_used) = if observable {
            (Some(usage.count_since(&names, ago(WINDOW_SHORT_DAYS))), Some(usage.count_since(&names, ago(WINDOW_LONG_DAYS))), usage.last(&names))
        } else {
            (None, None, None)
        };

        // 이 스킬을 언제부터 쓸 수 있었는지: 라이브러리에 들어온 시각과, 로그가 있는 에이전트에 (다시) 설치한 시각 중 늦은 쪽.
        let installed_at = enabled
            .iter()
            .filter(|t| usage.agents.contains(&t.agent) && on(&t.id))
            .filter_map(|t| man.get(&t.id, &s.slug).map(|r| r.at))
            .min()
            .unwrap_or(0);
        let known_since = s.created.max(installed_at);
        let days_ago = |at: u64| now.saturating_sub(at) / DAY_MS;
        let facts = Facts {
            installs,
            measured_installs,
            logs: usage.status,
            log_days: coverage_days,
            uses: usage.count_since(&names, ago(cfg.dead_after_days)),
            last_used_days: last_used.map(days_ago),
            age_days: (known_since != 0).then(|| days_ago(known_since)),
        };
        let Judgement { verdict, unmeasured, reasons } = judge(&facts, cfg.dead_after_days);

        totals.library_tokens += cost.tokens;
        if installed {
            totals.installed_skills += 1;
            totals.installed_tokens += cost.tokens;
        }
        if let (Some(t), Some(u)) = (totals.uses30.as_mut(), uses30) {
            *t += u;
        }
        if let (Some(t), Some(u)) = (totals.uses90.as_mut(), uses90) {
            *t += u;
        }
        if verdict == Verdict::Dead {
            totals.dead += 1;
            totals.dead_tokens += cost.tokens;
        }
        if let Some(sg) = &suggestion {
            totals.bloated += 1;
            totals.bloat_tokens += sg.saves_tokens;
        }
        skills.push(SkillHealth {
            slug: s.slug.clone(),
            name: s.name.clone(),
            cost,
            bloated: suggestion.is_some(),
            suggestion,
            installed,
            measured_install,
            uses30,
            uses90,
            last_used,
            verdict,
            unmeasured,
            reasons,
        });
    }

    let targets = enabled
        .iter()
        .map(|t| TargetCost {
            id: t.id.clone(),
            name: t.name.clone(),
            agent: t.agent,
            skills: t.skills.len(),
            tokens: t.skills.iter().map(|k| context_cost::skill_cost(&k.name, &k.description).tokens).sum(),
            measured: usage.agents.contains(&t.agent),
        })
        .collect();

    HealthReport {
        estimated: true,
        formula: context_cost::FORMULA,
        at: now,
        config: *cfg,
        windows: [WINDOW_SHORT_DAYS, WINDOW_LONG_DAYS],
        totals,
        usage: UsageInfo {
            measured,
            reason: match usage.status {
                LogStatus::Available => None,
                LogStatus::NoLogs => Some(Unmeasured::NoLogs),
                LogStatus::Unreadable => Some(Unmeasured::Unreadable),
            },
            sources: usage.sources.clone(),
            roots: usage.roots.iter().map(|p| targets::display_path(p, env)).collect(),
            files: usage.files,
            files_failed: usage.files_failed,
            bad_lines: usage.bad_lines,
            earliest: usage.earliest.filter(|_| measured),
            coverage_days,
            effective_days: coverage_days.map(|d| d.min(cfg.dead_after_days)),
            short_logs,
        },
        skills,
        targets,
        archived,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;
    use crate::library::Library;
    use crate::ops::{self, Ctx};
    use crate::snapshot::{self, resolve, Resolved};
    use crate::targets::builtin_targets;
    use transcripts::{Invocation, Source};

    const NOW: u64 = 1_796_342_400_000;
    const OLD: u64 = NOW - 200 * DAY_MS;

    struct World {
        t: TestDir,
        lib: Library,
        man: Manifest,
        targets: Vec<Resolved>,
        env: Env,
    }

    /// 라이브러리: used(Claude Code), idle(Claude Code), codex-only(Codex), loose(설치 안 됨)
    fn world() -> World {
        let t = TestDir::new("health");
        let env = Env { home: t.path().join("home"), codex_home: None };
        let targets = resolve(&builtin_targets(), &env);
        let lib = Library::new(t.path().join("lib"));
        for (name, desc) in [
            ("used", "Extracts text from PDFs. Use when the user works with PDF files."),
            ("idle", "한 번도 안 불리는 스킬이에요. 아무도 찾지 않을 때 써요."),
            ("codex-only", "Codex에만 설치한 스킬이에요. Codex에서 쓸 때 써요."),
            ("loose", "어디에도 설치하지 않은 스킬이에요. 필요할 때 써요."),
        ] {
            lib.create(name, desc).unwrap();
        }
        let mut w = World { t, lib, man: Manifest::default(), targets, env };
        let (cc, codex) = (w.targets[0].clone(), w.targets[1].clone());
        for (slug, r) in [("used", &cc), ("idle", &cc), ("codex-only", &codex)] {
            ops::install(&mut w.ctx(), slug, r).unwrap();
        }
        w.age_everything();
        w
    }

    impl World {
        fn ctx(&mut self) -> Ctx<'_> {
            Ctx { lib: &self.lib, trash: Box::leak(self.t.path().join("trash").into_boxed_path()), man: &mut self.man }
        }
        /// 스킬과 설치 기록이 오래전 것인 것처럼 만들어요 (갓 만든 스킬은 판단을 미루니까요).
        fn age_everything(&mut self) {
            let mut meta = self.lib.meta();
            for m in meta.skills.values_mut() {
                m.created = OLD;
            }
            self.lib.save_meta(&meta).unwrap();
            for recs in self.man.installs.values_mut() {
                for r in recs.values_mut() {
                    r.at = OLD;
                }
            }
        }
        fn report(&mut self, usage: &Usage, cfg: &Config) -> HealthReport {
            let (snap, _) = snapshot::build(&self.lib, &self.targets, &mut self.man, &self.env);
            build(&snap, &self.man, usage, archive::list(&self.lib), cfg, &self.env, NOW)
        }
    }

    fn inv(skill: &str, days_ago: u64, id: &str) -> Invocation {
        Invocation { skill: skill.into(), at: NOW - days_ago * DAY_MS, id: id.into(), source: Source::Tool }
    }

    fn logs(list: Vec<Invocation>, coverage_days: u64) -> Usage {
        Usage::from_invocations(list, Some(NOW - coverage_days * DAY_MS), vec![Agent::ClaudeCode])
    }

    fn by<'a>(r: &'a HealthReport, slug: &str) -> &'a SkillHealth {
        r.skills.iter().find(|s| s.slug == slug).unwrap()
    }

    #[test]
    fn report_separates_active_dead_unmeasured_and_not_installed() {
        let mut w = world();
        let usage = logs(vec![inv("used", 2, "1"), inv("used", 20, "2"), inv("used", 60, "3"), inv("codex-only", 500, "x")], 120);
        let r = w.report(&usage, &Config::default());

        assert!(r.estimated);
        assert_eq!(r.formula, context_cost::FORMULA);
        assert_eq!(r.windows, [30, 90]);

        let used = by(&r, "used");
        assert_eq!((used.uses30, used.uses90, used.last_used), (Some(2), Some(3), Some(NOW - 2 * DAY_MS)));
        assert_eq!((used.verdict, used.unmeasured), (Verdict::Active, None));
        assert!(used.installed && used.measured_install && used.cost.estimated);

        let idle = by(&r, "idle");
        assert_eq!((idle.uses30, idle.uses90, idle.last_used), (Some(0), Some(0), None));
        assert_eq!(idle.verdict, Verdict::Dead);

        // Codex에만 설치된 스킬은 Claude Code 로그로는 알 수 없어요 → 죽었다고 하지 않아요.
        let codex = by(&r, "codex-only");
        assert_eq!((codex.verdict, codex.unmeasured), (Verdict::Unmeasured, Some(Unmeasured::AgentNotMeasured)));
        assert!(codex.installed && !codex.measured_install);
        assert_eq!((codex.uses30, codex.uses90), (None, None), "0회가 아니라 알 수 없음이에요");
        assert_eq!(by(&r, "loose").uses30, None);

        let loose = by(&r, "loose");
        assert_eq!((loose.verdict, loose.installed), (Verdict::NotInstalled, false));

        // 합계: 오래 안 쓴 스킬 1개, 절약 = 그 스킬의 고정비.
        assert_eq!(r.totals.skills, 4);
        assert_eq!(r.totals.installed_skills, 3);
        assert_eq!((r.totals.uses30, r.totals.uses90), (Some(2), Some(3)));
        assert_eq!((r.totals.dead, r.totals.dead_tokens), (1, idle.cost.tokens));
        assert_eq!(r.totals.library_tokens, r.skills.iter().map(|s| s.cost.tokens).sum::<u32>());
        assert_eq!(r.totals.installed_tokens, r.totals.library_tokens - loose.cost.tokens);
        assert!(r.usage.measured && r.usage.reason.is_none());
        assert_eq!((r.usage.coverage_days, r.usage.effective_days, r.usage.short_logs), (Some(120), Some(30), false));

        // 설치 위치별 고정비: 그 폴더에 있는 스킬만 더해요.
        let cc = r.targets.iter().find(|t| t.id == "claude-code").unwrap();
        assert_eq!((cc.skills, cc.tokens, cc.measured), (2, used.cost.tokens + idle.cost.tokens, true));
        let cx = r.targets.iter().find(|t| t.id == "codex").unwrap();
        assert_eq!((cx.skills, cx.tokens, cx.measured), (1, codex.cost.tokens, false));
        assert!(r.targets.iter().all(|t| t.id != "gemini"), "꺼진 설치 위치는 안 나와요");
    }

    #[test]
    fn missing_logs_degrade_to_unmeasured_instead_of_zero() {
        let mut w = world();
        for (status, why) in [(LogStatus::NoLogs, Unmeasured::NoLogs), (LogStatus::Unreadable, Unmeasured::Unreadable)] {
            let r = w.report(&Usage::none(status), &Config::default());
            assert!(!r.usage.measured);
            assert_eq!(r.usage.reason, Some(why));
            assert_eq!((r.totals.uses30, r.totals.uses90), (None, None));
            assert_eq!((r.totals.dead, r.totals.dead_tokens), (0, 0), "로그가 없으면 죽었다고 하지 않아요");
            let idle = by(&r, "idle");
            assert_eq!((idle.uses30, idle.uses90, idle.last_used), (None, None, None));
            assert_eq!((idle.verdict, idle.unmeasured), (Verdict::Unmeasured, Some(why)));
            assert_eq!(by(&r, "loose").verdict, Verdict::NotInstalled);
            // 고정비는 로그와 상관없이 나와요.
            assert!(r.totals.installed_tokens > 0);
            assert_eq!((r.usage.coverage_days, r.usage.effective_days, r.usage.earliest), (None, None, None));
        }
        let json = serde_json::to_value(w.report(&Usage::none(LogStatus::NoLogs), &Config::default())).unwrap();
        assert!(json["skills"][0]["uses30"].is_null(), "null이지 0이 아니에요");
        assert_eq!(json["usage"]["reason"], "noLogs");
        assert_eq!(json["estimated"], true);
    }

    #[test]
    fn short_log_history_is_not_enough_to_call_a_skill_dead() {
        let mut w = world();
        let r = w.report(&logs(vec![inv("used", 1, "1")], 3), &Config::default());
        assert!(r.usage.short_logs);
        assert_eq!((r.usage.coverage_days, r.usage.effective_days), (Some(3), Some(3)));
        assert_eq!((by(&r, "idle").verdict, by(&r, "idle").unmeasured), (Verdict::Unmeasured, Some(Unmeasured::ShortLogs)));
        assert_eq!(by(&r, "used").verdict, Verdict::Active, "쓴 흔적이 있으면 로그가 짧아도 활성이에요");
        assert_eq!(r.totals.dead, 0);
        // 로그가 기준 기간보다 짧으면 판단 기간도 그만큼이에요.
        let r = w.report(&logs(vec![], 12), &Config::default());
        assert_eq!((r.usage.effective_days, r.usage.short_logs), (Some(12), false));
        assert_eq!(by(&r, "idle").verdict, Verdict::Dead);
        // 가장 이른 시각을 모르면 판단하지 않아요.
        let r = w.report(&Usage::from_invocations(vec![], None, vec![Agent::ClaudeCode]), &Config::default());
        assert!(r.usage.short_logs);
        assert_eq!(r.totals.dead, 0);
    }

    #[test]
    fn new_or_recently_installed_skills_are_not_judged_yet() {
        let mut w = world();
        // 5일 전에 만든 스킬
        w.lib.create("fresh", "갓 만든 스킬이에요. 새 작업을 할 때 써요.").unwrap();
        let cc = w.targets[0].clone();
        ops::install(&mut w.ctx(), "fresh", &cc).unwrap();
        let mut meta = w.lib.meta();
        meta.skills.get_mut("fresh").unwrap().created = NOW - 5 * DAY_MS;
        w.lib.save_meta(&meta).unwrap();
        w.man.installs.get_mut("claude-code").unwrap().get_mut("fresh").unwrap().at = NOW - 5 * DAY_MS;
        // 오래된 스킬이지만 10일 전에야 Claude Code에 설치했어요.
        w.man.installs.get_mut("claude-code").unwrap().get_mut("idle").unwrap().at = NOW - 10 * DAY_MS;

        let r = w.report(&logs(vec![inv("used", 1, "1")], 120), &Config::default());
        assert_eq!(by(&r, "fresh").verdict, Verdict::TooNew);
        assert_eq!(by(&r, "idle").verdict, Verdict::TooNew);
        assert_eq!(r.totals.dead, 0);
        // 기준 기간을 7일로 줄이면 10일 된 설치는 판단 대상이에요. 5일 된 건 여전히 아니에요.
        let r = w.report(&logs(vec![], 120), &Config { dead_after_days: 7, ..Config::default() });
        assert_eq!(by(&r, "idle").verdict, Verdict::Dead);
        assert_eq!(by(&r, "fresh").verdict, Verdict::TooNew);
    }

    #[test]
    fn verdicts_carry_the_actual_value_and_the_limit() {
        use ReasonCode::*;
        let r = |code, actual: Option<u64>, limit: Option<u64>| Reason { code, actual, limit };
        let mut w = world();
        // 45일 전에 마지막으로 쓴 스킬: 30일 기준으로 죽었고, 근거에 실제 값과 기준이 같이 나와요.
        let rep = w.report(&logs(vec![inv("idle", 45, "1")], 120), &Config::default());
        assert_eq!(
            by(&rep, "idle").reasons,
            vec![
                r(LastUsed, Some(45), Some(30)),
                r(Uses, Some(0), Some(30)),
                r(MeasuredInstalls, Some(1), Some(1)),
                r(Age, Some(200), Some(30)),
                r(LogDays, Some(120), Some(7)),
            ]
        );
        // 읽은 로그에 기록이 없으면 며칠 전인지 지어내지 않아요.
        assert_eq!(by(&rep, "used").verdict, Verdict::Dead);
        assert_eq!(by(&rep, "used").reasons[0], r(LastUsed, None, Some(30)));
        // 죽지 않은 판정에도 이유가 있어요.
        assert_eq!(by(&rep, "loose").reasons, vec![r(Installs, Some(0), Some(1))]);
        assert_eq!(by(&rep, "codex-only").reasons, vec![r(MeasuredInstalls, Some(0), Some(1))]);
        let rep = w.report(&logs(vec![], 3), &Config::default());
        assert_eq!(by(&rep, "idle").reasons, vec![r(LogDays, Some(3), Some(7))]);
        let rep = w.report(&Usage::none(LogStatus::Unreadable), &Config::default());
        assert_eq!(by(&rep, "idle").reasons, vec![r(LogsUnreadable, None, None)]);
        let json = serde_json::to_value(&w.report(&logs(vec![], 120), &Config::default()).skills).unwrap();
        let idle = json.as_array().unwrap().iter().find(|s| s["slug"] == "idle").unwrap();
        assert_eq!(idle["reasons"][0], serde_json::json!({ "code": "lastUsed", "actual": null, "limit": 30 }));
    }

    #[test]
    fn unknown_age_counts_as_old_and_the_boundary_day_is_dead() {
        let f = Facts {
            installs: 1,
            measured_installs: 1,
            logs: LogStatus::Available,
            log_days: Some(120),
            uses: 0,
            last_used_days: None,
            age_days: None,
        };
        assert_eq!(judge(&f, 30).verdict, Verdict::Dead);
        assert_eq!(judge(&Facts { age_days: Some(29), ..f }, 30).verdict, Verdict::TooNew);
        assert_eq!(judge(&Facts { age_days: Some(30), ..f }, 30).verdict, Verdict::Dead);
    }

    #[test]
    fn dead_window_is_configurable() {
        let mut w = world();
        let usage = logs(vec![inv("idle", 45, "1")], 200);
        let r = w.report(&usage, &Config::default());
        assert_eq!((by(&r, "idle").uses30, by(&r, "idle").uses90), (Some(0), Some(1)));
        assert_eq!(by(&r, "idle").verdict, Verdict::Dead, "30일 기준으로는 죽었어요");
        let cfg = Config { dead_after_days: 90, ..Config::default() };
        assert_eq!(lookback_days(&cfg), 90);
        let r = w.report(&usage, &cfg);
        assert_eq!(by(&r, "idle").verdict, Verdict::Active, "90일 기준으로는 살아 있어요");
        assert_eq!(r.usage.effective_days, Some(90));
        assert_eq!(lookback_days(&Config { dead_after_days: 180, ..cfg }), 180);
        assert_eq!(lookback_days(&Config { dead_after_days: 7, ..cfg }), 90);
    }

    #[test]
    fn usage_matches_frontmatter_name_when_folder_differs() {
        let mut w = world();
        // 폴더는 used인데 name이 다른 스킬 (설치 위치에서 가져온 스킬에 흔해요)
        let raw = std::fs::read_to_string(w.lib.path("used").join("SKILL.md")).unwrap().replace("name: used", "name: pdf-helper");
        std::fs::write(w.lib.path("used").join("SKILL.md"), raw).unwrap();
        let r = w.report(&logs(vec![inv("pdf-helper", 1, "a"), inv("used", 2, "b"), inv("other:used", 2, "c")], 120), &Config::default());
        assert_eq!(by(&r, "used").uses30, Some(2));
    }

    #[test]
    fn bloated_descriptions_are_flagged_with_a_suggestion_and_never_edited() {
        let mut w = world();
        let long = format!("Does a thing. {}Use when the user asks for the thing.", "Padding sentence that says nothing new. ".repeat(40));
        let raw = crate::skill::compose("idle", &long, "# body\n");
        std::fs::write(w.lib.path("idle").join("SKILL.md"), &raw).unwrap();

        let r = w.report(&logs(vec![], 120), &Config::default());
        let idle = by(&r, "idle");
        assert!(idle.bloated);
        let sg = idle.suggestion.as_ref().unwrap();
        assert!(sg.draft.contains("Use when the user asks for the thing."));
        assert_eq!((r.totals.bloated, r.totals.bloat_tokens), (1, sg.saves_tokens));
        assert!(!by(&r, "used").bloated && by(&r, "used").suggestion.is_none());
        assert_eq!(std::fs::read_to_string(w.lib.path("idle").join("SKILL.md")).unwrap(), raw, "리포트는 파일을 고치지 않아요");

        // 기준을 낮추면 더 많이 잡혀요.
        let r = w.report(&logs(vec![], 120), &Config { desc_max_chars: 20, ..Config::default() });
        assert_eq!(r.totals.bloated, 4);
        assert_eq!(r.config.desc_max_chars, 20);
    }

    #[test]
    fn archived_skills_leave_the_report_and_show_as_savings() {
        let mut w = world();
        let usage = logs(vec![inv("used", 1, "1")], 120);
        let before = w.report(&usage, &Config::default());
        let idle_cost = by(&before, "idle").cost.tokens;
        let targets = w.targets.clone();
        archive::archive(&mut w.ctx(), "idle", &targets).unwrap();

        let r = w.report(&usage, &Config::default());
        assert!(r.skills.iter().all(|s| s.slug != "idle"));
        assert_eq!((r.totals.dead, r.totals.dead_tokens), (0, 0));
        assert_eq!((r.totals.archived, r.totals.archived_tokens), (1, idle_cost));
        assert_eq!(r.totals.installed_tokens, before.totals.installed_tokens - idle_cost);
        assert_eq!(r.archived[0].slug, "idle");
        let cc = r.targets.iter().find(|t| t.id == "claude-code").unwrap();
        assert_eq!(cc.skills, 1, "설치본도 치워져서 Claude Code 고정비가 줄어요");

        archive::unarchive(&mut w.ctx(), "idle", &targets).unwrap();
        let r = w.report(&usage, &Config::default());
        assert_eq!(r.totals.installed_tokens, before.totals.installed_tokens);
        assert!(r.archived.is_empty());
    }

    #[test]
    fn roots_are_shown_relative_to_home() {
        let mut w = world();
        let mut usage = logs(vec![], 120);
        usage.roots = vec![w.env.home.join(".claude/projects"), "/elsewhere/projects".into()];
        usage.sources = vec!["claude-code"];
        let r = w.report(&usage, &Config::default());
        assert_eq!(r.usage.roots, vec!["~/.claude/projects".to_string(), "/elsewhere/projects".to_string()]);
        assert_eq!(r.usage.sources, vec!["claude-code"]);
    }
}
