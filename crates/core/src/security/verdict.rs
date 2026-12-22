//! 찾은 것들을 위험 점수(0–100), 판정, 안내로 바꿔요 (원본 `verdict.ts`).

use super::{Category, Finding, Guidance, Severity, Verdict};
use std::cmp::Ordering;

pub fn severity_weight(s: Severity) -> f64 {
    match s {
        Severity::Info => 0.0,
        Severity::Low => 3.0,
        Severity::Medium => 10.0,
        Severity::High => 25.0,
        Severity::Critical => 50.0,
    }
}

/// 점수 구간. critical 한 건(가중치 50)이면 BLOCK이에요.
pub const BLOCK_THRESHOLD: u32 = 50;
pub const CAUTION_THRESHOLD: u32 = 10;
/// 신뢰 신호는 이 이상 보탤 수 없어요. 그래서 혼자서는 BLOCK을 만들지 못해요.
pub const TRUST_SCORE_CAP: f64 = 20.0;
/// 같은 룰이 여러 번 걸리면 한 건마다 25%씩, 한 건 가중치의 두 배까지 더해요.
const REPEAT_FACTOR: f64 = 0.25;
const REPEAT_CAP: f64 = 2.0;

fn score_of<'a>(findings: impl Iterator<Item = &'a Finding>) -> f64 {
    // 룰이 처음 나온 순서를 지켜서 더해요 (원본의 Map 순서).
    let mut by_rule: Vec<(&str, Vec<f64>)> = Vec::new();
    for f in findings {
        let w = severity_weight(f.severity);
        match by_rule.iter_mut().find(|(id, _)| *id == f.rule_id) {
            Some((_, list)) => list.push(w),
            None => by_rule.push((&f.rule_id, vec![w])),
        }
    }
    let mut total = 0.0;
    for (_, mut weights) in by_rule {
        weights.sort_by(|a, b| b.partial_cmp(a).unwrap_or(Ordering::Equal));
        let top = weights.first().copied().unwrap_or(0.0);
        let rest: f64 = weights.iter().skip(1).map(|w| w * REPEAT_FACTOR).sum();
        total += (top * REPEAT_CAP).min(top + rest);
    }
    total
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub verdict: Verdict,
    pub score: u32,
}

/// JS의 `Math.round` (0.5는 올림).
fn js_round(x: f64) -> u32 {
    (x + 0.5).floor().max(0.0) as u32
}

pub fn assess(findings: &[Finding]) -> Assessment {
    let technical_score = score_of(findings.iter().filter(|f| f.category != Category::TrustSignals));
    let trust_score =
        TRUST_SCORE_CAP.min(score_of(findings.iter().filter(|f| f.category == Category::TrustSignals)));
    let raw = js_round(technical_score + trust_score);
    let has_critical =
        findings.iter().any(|f| f.category != Category::TrustSignals && f.severity == Severity::Critical);
    let has_medium = findings.iter().any(|f| f.severity >= Severity::Medium);

    // 원본이 못 보던 글에서 찾은 건은 물어보게 하지만, 평범한 설치 줄과 더해지거나 여러 번 나와도 BLOCK이 되지는
    // 않아요. 그 자체로 분명할 때(critical, 또는 무시하라는 지시와 숨기라는 지시가 같이 있을 때)만 막아요.
    let known = findings.iter().filter(|f| f.category != Category::TrustSignals && !f.extra);
    let ordered = |rule: &str| {
        findings.iter().any(|f| f.extra && f.rule_id == rule && f.severity >= Severity::High)
    };
    let hides_an_override = ordered("PI-001") && ordered("PI-004");
    if has_critical || hides_an_override || score_of(known) >= BLOCK_THRESHOLD as f64 {
        return Assessment { verdict: Verdict::Block, score: raw.clamp(BLOCK_THRESHOLD, 100) };
    }
    if has_medium || raw >= CAUTION_THRESHOLD {
        // 약한 신뢰 신호가 쌓여도 점수는 CAUTION 구간 안에 둬요.
        return Assessment { verdict: Verdict::Caution, score: raw.clamp(CAUTION_THRESHOLD, BLOCK_THRESHOLD - 1) };
    }
    Assessment { verdict: Verdict::Safe, score: raw.min(CAUTION_THRESHOLD - 1) }
}

pub const UNVERIFIED_LABEL: &str = "CONTENT NOT VERIFIED";

/// 판정은 읽은 것만 보증할 수 있어요. 대상의 내용을 하나도 분석하지 못했으면
/// 결과를 CAUTION 아래로 내리지 않고, 그 이유를 안내의 첫 줄에 둬요.
pub fn apply_unverified_floor(
    assessment: Assessment,
    guidance: Option<Guidance>,
    reason: &str,
) -> (Assessment, Guidance) {
    let step = format!(
        "{UNVERIFIED_LABEL}: {reason} mcp-firewall has not read the code that would be installed, so this is not a clearance. Obtain the source (clone the repository, download and unpack the archive) and scan that local path before installing."
    );
    if assessment.verdict != Verdict::Safe {
        let g = guidance.unwrap_or(Guidance { summary: String::new(), steps: Vec::new() });
        let mut steps = vec![step];
        steps.extend(g.steps);
        return (assessment, Guidance { summary: g.summary, steps });
    }
    (
        Assessment { verdict: Verdict::Caution, score: assessment.score.max(CAUTION_THRESHOLD) },
        Guidance {
            summary: "Content not verified. No finding does not mean safe here: nothing that would be installed was analysed. Do not install on the basis of this result; ask the user.".to_string(),
            steps: vec![step],
        },
    )
}

pub const PARTIAL_LABEL: &str = "SCAN INCOMPLETE";

/// 일부만 읽었을 때 (한도에 걸렸거나, 큰 파일의 앞부분만 봤거나, 읽지 못한 파일이 있을 때).
/// 원본(mcp-firewall)은 이런 일을 알림으로만 남기지만, 이 앱은 SAFE면 묻지 않고 가져오고 설치하니까
/// 읽지 못한 부분이 있는 결과는 CAUTION 아래로 내리지 않아요.
pub fn apply_partial_floor(
    assessment: Assessment,
    guidance: Option<Guidance>,
    reason: &str,
) -> (Assessment, Guidance) {
    let step = format!(
        "{PARTIAL_LABEL}: {reason} The part that was not read can hold anything, so this result does not cover it. Review those files yourself before installing."
    );
    if assessment.verdict != Verdict::Safe {
        let g = guidance.unwrap_or(Guidance { summary: String::new(), steps: Vec::new() });
        let mut steps = vec![step];
        steps.extend(g.steps);
        return (assessment, Guidance { summary: g.summary, steps });
    }
    (
        Assessment { verdict: Verdict::Caution, score: assessment.score.max(CAUTION_THRESHOLD) },
        Guidance {
            summary: "Scan incomplete. Part of the content was not analysed, so no finding does not mean safe here. Review the unscanned files before installing.".to_string(),
            steps: vec![step],
        },
    )
}

/// 심각한 것부터, 그다음 룰 ID · 파일 · 줄 순서.
pub fn sort_findings(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.file.as_deref().unwrap_or("").cmp(b.file.as_deref().unwrap_or("")))
            .then_with(|| a.line.unwrap_or(0).cmp(&b.line.unwrap_or(0)))
    });
    findings
}

/// 조건부 사용 안내: 설치하기 전에 무엇을 지우거나 확인해야 하는지.
pub fn build_guidance(verdict: Verdict, findings: &[Finding]) -> Option<Guidance> {
    if verdict == Verdict::Safe {
        return None;
    }
    let relevant: Vec<Finding> =
        sort_findings(findings.to_vec()).into_iter().filter(|f| f.severity >= Severity::Low).collect();
    let mut steps: Vec<String> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for f in &relevant {
        if seen.contains(&f.rule_id.as_str()) {
            continue;
        }
        seen.push(&f.rule_id);
        let same: Vec<&Finding> = relevant.iter().filter(|x| x.rule_id == f.rule_id).collect();
        let places: Vec<String> = same
            .iter()
            .filter_map(|x| x.file.as_deref().filter(|p| !p.is_empty()).map(|p| (p, x.line)))
            .take(3)
            .map(|(p, line)| match line {
                Some(n) if n > 0 => format!("{p}:{n}"),
                _ => p.to_string(),
            })
            .collect();
        let location = if places.is_empty() {
            String::new()
        } else {
            let more = same.len() as i64 - 3;
            let tail = if more > 0 { format!(", +{more} more") } else { String::new() };
            format!(" [{}{}]", places.join(", "), tail)
        };
        steps.push(format!("{} {}{}: {}", f.rule_id, f.title, location, f.remediation));
        if steps.len() >= 12 {
            break;
        }
    }
    if verdict == Verdict::Block {
        steps.push("Re-run mcp-firewall after the items above are removed; install only once the verdict is SAFE or every remaining CAUTION item has been verified by a human.".to_string());
        return Some(Guidance {
            summary: "Do NOT install. The target contains patterns that are malicious or indistinguishable from malware. Stop and tell the user what was found; do not attempt a partial install.".to_string(),
            steps,
        });
    }
    steps.push("If you proceed: pin an exact version / commit, install with lifecycle scripts disabled (e.g. `npm install --ignore-scripts`), and grant the minimum permissions.".to_string());
    Some(Guidance {
        summary: "Install only after the points below have been verified. Ask the user for explicit confirmation and show them these findings first.".to_string(),
        steps,
    })
}
