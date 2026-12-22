//! 모든 엔진이 같이 쓰는 데이터 기반 룰 실행기예요 (원본 `engines/runner.ts`).

use super::text::snippet_around;
use super::{Engine, Finding, Match, Rule, RuleMeta, ScanContext, ScanFile};

const DEFAULT_MAX_PER_FILE: usize = 3;

pub fn to_finding(meta: &RuleMeta, m: Match, file: Option<&ScanFile>) -> Finding {
    let mut severity = m.severity.unwrap_or(meta.severity);
    if m.severity.is_none() {
        if let (Some(doc), Some(f)) = (meta.agent_doc_severity, file) {
            if f.is_agent_doc {
                severity = doc;
            }
        }
    }
    let description = match &m.detail {
        Some(d) => format!("{} {}", meta.description, d),
        None => meta.description.to_string(),
    };
    Finding {
        rule_id: meta.id.to_string(),
        category: meta.category,
        severity,
        title: meta.title.to_string(),
        file: m.file.or_else(|| file.map(|f| f.path.clone())),
        line: m.line,
        snippet: m.snippet,
        description,
        remediation: meta.remediation.to_string(),
        detail: m.detail,
        extra: m.extra,
        order: m.order,
    }
}

fn max_per_file(rule: &Rule) -> usize {
    rule.meta.max_per_file.unwrap_or(DEFAULT_MAX_PER_FILE)
}

fn run_patterns(rule: &Rule, file: &ScanFile) -> Vec<Match> {
    let mut out = Vec::new();
    let Some(patterns) = rule.patterns else { return out };
    let max = max_per_file(rule);
    for (i, line) in file.lines().enumerate() {
        if out.len() >= max {
            break;
        }
        if line.is_empty() {
            continue;
        }
        for spec in patterns.iter() {
            let Some(m) = spec.re.find(line) else { continue };
            out.push(Match {
                line: Some(i as u32 + 1),
                snippet: Some(snippet_around(line, m.start(), m.end() - m.start())),
                severity: spec.severity,
                detail: spec.label.map(|l| format!("Matched: {l}.")),
                ..Match::default()
            });
            break;
        }
    }
    out
}

/// 룰 하나를 파일 하나에 돌려요.
pub fn run_rule_on_file(rule: &Rule, file: &ScanFile, ctx: &ScanContext) -> Vec<Finding> {
    let applies = match rule.applies {
        Some(f) => f(file),
        None => file.is_text(),
    };
    if !applies {
        return Vec::new();
    }
    let mut matches = run_patterns(rule, file);
    if let Some(check) = rule.check {
        matches.extend(check(file, ctx).into_iter().take(max_per_file(rule)));
    }
    matches.into_iter().map(|m| to_finding(rule.meta, m, Some(file))).collect()
}

pub fn run_rules(rules: &[Rule], ctx: &ScanContext) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in rules {
        if rule.patterns.is_some() || rule.check.is_some() {
            for file in ctx.files {
                findings.extend(run_rule_on_file(rule, file, ctx));
            }
        }
        if let Some(check_project) = rule.check_project {
            for m in check_project(ctx) {
                let file = m.file.as_ref().and_then(|p| ctx.files.iter().find(|f| &f.path == p));
                findings.push(to_finding(rule.meta, m, file));
            }
        }
    }
    findings
}

pub fn run_engine(engine: &Engine, ctx: &ScanContext) -> Vec<Finding> {
    match engine.run {
        Some(run) => run(ctx),
        None => run_rules(engine.rules, ctx),
    }
}
