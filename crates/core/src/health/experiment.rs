//! 스킬 on/off A/B 비교용 실행 기록 스키마 — **구조만** 있어요.
//!
//! "발동 횟수"는 스킬이 불렸는지만 알려 줘요. 스킬이 실제로 결과를 좋게 만드는지는
//! 같은 작업을 스킬을 켠 채(on)·끈 채(off)로 돌려 비교해야 알 수 있어요.
//! 이 파일은 그 비교에 쓸 기록 한 줄의 모양과, 두 묶음을 요약하는 순수 계산만 정의해요.
//!
//! 아직 **없는 것** (설계 메모는 `docs/SKILL-HEALTH.md`):
//! - 실행기: 에이전트를 실제로 돌리고 스킬을 켜고 끄는 부분
//! - 기록 수집: 로그에서 토큰·턴 수를 읽어 [`AbRun`]을 채우는 부분
//! - 저장 위치와 화면
//!
//! 그래서 지금은 앱 어디에서도 이 타입을 만들거나 저장하지 않아요.

use crate::targets::Agent;
use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;

/// 스킬을 켠 쪽인지 끈 쪽인지.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Arm {
    On,
    Off,
}

/// 실행 결과. 판정은 사람이 하거나(수동), 작업에 딸린 검사 명령이 해요.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Pass,
    Fail,
    /// 아직 판정하지 않았어요.
    #[default]
    Unknown,
}

/// 실행 한 번의 기록.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AbRun {
    pub id: String,
    /// 비교 대상 스킬 (라이브러리 폴더 이름)
    pub skill: String,
    pub arm: Option<Arm>,
    /// 같은 작업끼리만 비교해요. 작업을 가리키는 이름(프롬프트 파일 이름 등).
    pub task: String,
    pub agent: Option<Agent>,
    pub model: String,
    pub started: u64,
    pub finished: u64,
    pub outcome: Outcome,
    /// 에이전트 로그에서 읽은 값. 모르면 `None` (0과 달라요).
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub turns: Option<u32>,
    /// on 쪽에서 스킬이 실제로 발동했는지. 발동하지 않은 on 실행은 off와 다를 게 없어요.
    pub skill_fired: Option<bool>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AbLog {
    pub v: u32,
    pub runs: Vec<AbRun>,
}

/// 한쪽(on 또는 off) 실행 묶음의 요약.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArmSummary {
    pub runs: u32,
    pub passed: u32,
    /// 판정이 끝난 실행 수 (pass + fail)
    pub judged: u32,
    /// 토큰을 아는 실행들의 평균 (입력 + 출력). 하나도 모르면 `None`.
    pub avg_tokens: Option<u64>,
    /// on 쪽에서 스킬이 발동한 실행 수
    pub fired: u32,
}

/// 스킬·작업 하나에 대한 on/off 요약. 표본 수가 작으면 결론을 내리지 말라고 `runs`를 그대로 보여 줘요.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub skill: String,
    pub task: String,
    pub on: ArmSummary,
    pub off: ArmSummary,
}

/// 같은 스킬·작업의 실행들을 on/off로 나눠 요약해요. `arm`이 없는 기록은 세지 않아요.
pub fn compare(log: &AbLog, skill: &str, task: &str) -> Comparison {
    let mut c = Comparison { skill: skill.into(), task: task.into(), ..Default::default() };
    let mut tokens: [(u64, u64); 2] = [(0, 0); 2];
    for r in log.runs.iter().filter(|r| r.skill == skill && r.task == task) {
        let (s, t) = match r.arm {
            Some(Arm::On) => (&mut c.on, &mut tokens[0]),
            Some(Arm::Off) => (&mut c.off, &mut tokens[1]),
            None => continue,
        };
        s.runs += 1;
        match r.outcome {
            Outcome::Pass => {
                s.passed += 1;
                s.judged += 1;
            }
            Outcome::Fail => s.judged += 1,
            Outcome::Unknown => {}
        }
        if r.skill_fired == Some(true) {
            s.fired += 1;
        }
        if let (Some(i), Some(o)) = (r.input_tokens, r.output_tokens) {
            t.0 += i + o;
            t.1 += 1;
        }
    }
    c.on.avg_tokens = (tokens[0].1 > 0).then(|| tokens[0].0 / tokens[0].1);
    c.off.avg_tokens = (tokens[1].1 > 0).then(|| tokens[1].0 / tokens[1].1);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: &str, arm: Arm, outcome: Outcome, tokens: Option<(u64, u64)>) -> AbRun {
        AbRun {
            id: id.into(),
            skill: "pdf-tools".into(),
            arm: Some(arm),
            task: "extract-table".into(),
            agent: Some(Agent::ClaudeCode),
            model: "some-model".into(),
            started: 1,
            finished: 2,
            outcome,
            input_tokens: tokens.map(|t| t.0),
            output_tokens: tokens.map(|t| t.1),
            turns: Some(3),
            skill_fired: Some(arm == Arm::On),
            notes: String::new(),
        }
    }

    #[test]
    fn schema_roundtrips_and_tolerates_missing_fields() {
        let log = AbLog { v: VERSION, runs: vec![run("a", Arm::On, Outcome::Pass, Some((1000, 200)))] };
        let json = serde_json::to_string(&log).unwrap();
        assert!(json.contains("\"arm\":\"on\"") && json.contains("\"skillFired\":true") && json.contains("\"agent\":\"claude-code\""));
        assert_eq!(serde_json::from_str::<AbLog>(&json).unwrap(), log);
        // 모르는 값은 0이 아니라 없음이에요.
        let sparse: AbLog = serde_json::from_str(r#"{"v":1,"runs":[{"id":"x","skill":"s","task":"t"}]}"#).unwrap();
        let r = &sparse.runs[0];
        assert_eq!((r.arm, r.outcome, r.input_tokens, r.skill_fired), (None, Outcome::Unknown, None, None));
    }

    #[test]
    fn compare_splits_arms_and_ignores_unknowns() {
        let mut log = AbLog { v: VERSION, runs: vec![] };
        log.runs.push(run("1", Arm::On, Outcome::Pass, Some((1000, 200))));
        log.runs.push(run("2", Arm::On, Outcome::Fail, Some((2000, 400))));
        log.runs.push(run("3", Arm::On, Outcome::Unknown, None));
        log.runs.push(run("4", Arm::Off, Outcome::Fail, Some((500, 100))));
        log.runs.push(AbRun { arm: None, ..run("5", Arm::Off, Outcome::Pass, None) });
        log.runs.push(AbRun { task: "other".into(), ..run("6", Arm::Off, Outcome::Pass, None) });

        let c = compare(&log, "pdf-tools", "extract-table");
        assert_eq!(c.on, ArmSummary { runs: 3, passed: 1, judged: 2, avg_tokens: Some(1800), fired: 3 });
        assert_eq!(c.off, ArmSummary { runs: 1, passed: 0, judged: 1, avg_tokens: Some(600), fired: 0 });
        let none = compare(&log, "nope", "extract-table");
        assert_eq!((none.on.runs, none.off.runs, none.on.avg_tokens), (0, 0, None));
    }
}
