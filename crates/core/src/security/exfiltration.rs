//! 엔진 4: 유출 (원본 `engines/exfiltration.ts`).
//! 민감한 데이터를 읽는 곳(출처)과 밖으로 내보내는 길(싱크)을 엮어서,
//! 따로따로 두 건이 아니라 **한 건**으로 보고해요.

use super::re::{rx, test, Lazy, Spec};
use super::runner::to_finding;
use super::tables::{EGRESS_DESTINATIONS, NETWORK_CALLS, SENSITIVE_SOURCES};
use super::text::{js_trim, snip};
use super::{rule_meta, Category, Engine, FileKind, Finding, Match, Rule, RuleMeta, ScanContext, ScanFile, Severity};
use std::sync::LazyLock;

/// 일반 네트워크 호출은 출처에서 이 줄 수 이내일 때만 사슬로 봐요.
pub const PROXIMITY_LINES: u32 = 40;

#[derive(Clone)]
struct Hit {
    file: String,
    /// 라벨이 처음 나온 줄.
    line: u32,
    /// 라벨이 나온 모든 줄.
    lines: Vec<u32>,
    label: &'static str,
    text: String,
    weak: bool,
}

static COMMENT_LINE: Lazy = LazyLock::new(|| rx(r"^\s*(\/\/|#(?!!)|\*|\/\*|<!--|--\s|;)", ""));

fn collect(file: &ScanFile, specs: &[Spec]) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    // 코드의 주석은 동작을 설명할 뿐 실행하지 않아요. 지침 파일은 글이라서 모든 줄을 봐요.
    let skip_comments = file.kind != FileKind::Markdown;
    for (i, line) in file.lines().enumerate() {
        if line.is_empty() || (skip_comments && test(&COMMENT_LINE, line)) {
            continue;
        }
        let n = i as u32 + 1;
        for spec in specs {
            if !test(&spec.re, line) {
                continue;
            }
            let label = spec.label.unwrap_or("match");
            match hits.iter_mut().find(|h| h.label == label) {
                Some(existing) => existing.lines.push(n),
                None => hits.push(Hit {
                    file: file.path.clone(),
                    line: n,
                    lines: vec![n],
                    label,
                    text: line.to_string(),
                    weak: spec.severity == Some(Severity::Low),
                }),
            }
        }
    }
    hits
}

struct Pair<'a> {
    distance: u32,
    source: &'a Hit,
    sink: &'a Hit,
}

/// 오름차순으로 쌓인 두 줄 번호 목록 사이의 가장 가까운 거리. 둘 중 하나가 비면 `None`.
/// 모든 쌍을 비교하지 않고 두 목록을 한 번씩만 훑어요 (같은 줄이 수만 번 걸리는 파일도 금방 끝나요).
fn min_distance(xs: &[u32], ys: &[u32]) -> Option<u32> {
    let (mut i, mut j) = (0, 0);
    let mut best: Option<u32> = None;
    while i < xs.len() && j < ys.len() {
        let d = xs[i].abs_diff(ys[j]);
        if best.is_none_or(|b| d < b) {
            best = Some(d);
        }
        if d == 0 {
            break;
        }
        if xs[i] < ys[j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    best
}

/// 가장 가까운 (출처, 내보내는 곳) 쌍. 거리가 같으면 먼저 나온 쌍을 골라요 (원본과 같은 순서).
fn nearest<'a>(a: &'a [Hit], b: &'a [Hit]) -> Option<Pair<'a>> {
    let mut best: Option<Pair<'a>> = None;
    for source in a {
        for sink in b {
            let Some(distance) = min_distance(&source.lines, &sink.lines) else { continue };
            if best.as_ref().is_none_or(|p| distance < p.distance) {
                best = Some(Pair { distance, source, sink });
            }
        }
    }
    best
}

fn applies(f: &ScanFile) -> bool {
    f.is_executable() || f.is_agent_doc || f.kind == FileKind::Config
}

fn describe(hits: &[Hit]) -> String {
    hits.iter().take(6).map(|h| format!("{} ({}:{})", h.label, h.file, h.line)).collect::<Vec<_>>().join("; ")
}

fn lower(s: Severity) -> Severity {
    match s {
        Severity::Critical => Severity::High,
        Severity::High => Severity::Medium,
        Severity::Medium | Severity::Low => Severity::Low,
        Severity::Info => Severity::Info,
    }
}

fn meta(id: &str) -> &'static RuleMeta {
    rule_meta(id).unwrap_or_else(|| panic!("unknown security rule {id}"))
}

fn chain_snippet(source: &Hit, sink: &Hit) -> String {
    snip(&format!("{} ⇒ {}", js_trim(&source.text), js_trim(&sink.text)))
}

fn run(ctx: &ScanContext) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut lone_sources: Vec<(&ScanFile, Vec<Hit>)> = Vec::new();
    let mut lone_sinks: Vec<(&ScanFile, Vec<Hit>)> = Vec::new();

    for file in ctx.files {
        if !applies(file) {
            continue;
        }
        let sources = collect(file, &SENSITIVE_SOURCES);
        let sinks = collect(file, &EGRESS_DESTINATIONS);
        if sources.is_empty() && sinks.is_empty() {
            continue;
        }
        let all_weak = sources.iter().all(|s| s.weak);

        if !sources.is_empty() && !sinks.is_empty() {
            if let Some(pair) = nearest(&sources, &sinks) {
                findings.push(to_finding(
                    meta("EX-003"),
                    Match {
                        line: Some(pair.source.line),
                        snippet: Some(chain_snippet(pair.source, pair.sink)),
                        severity: Some(if all_weak { Severity::High } else { Severity::Critical }),
                        detail: Some(format!("Sources: {}. Sinks: {}.", describe(&sources), describe(&sinks))),
                        ..Match::default()
                    },
                    Some(file),
                ));
            }
            continue;
        }
        if !sources.is_empty() {
            let calls = collect(file, &NETWORK_CALLS);
            match nearest(&sources, &calls) {
                Some(pair) if pair.distance <= PROXIMITY_LINES => {
                    findings.push(to_finding(
                        meta("EX-003"),
                        Match {
                            line: Some(pair.source.line),
                            snippet: Some(chain_snippet(pair.source, pair.sink)),
                            severity: Some(if all_weak { Severity::Medium } else { Severity::High }),
                            detail: Some(format!(
                                "Sources: {}. Network call {} line(s) away: {} ({}:{}).",
                                describe(&sources),
                                pair.distance,
                                pair.sink.label,
                                file.path,
                                pair.sink.line
                            )),
                            ..Match::default()
                        },
                        Some(file),
                    ));
                }
                _ => lone_sources.push((file, sources)),
            }
            continue;
        }
        lone_sinks.push((file, sinks));
    }

    if !lone_sources.is_empty() && !lone_sinks.is_empty() {
        let sources: Vec<Hit> = lone_sources.iter().flat_map(|(_, h)| h.iter().cloned()).collect();
        let sinks: Vec<Hit> = lone_sinks.iter().flat_map(|(_, h)| h.iter().cloned()).collect();
        let rule = meta("EX-004");
        findings.push(to_finding(
            rule,
            Match {
                line: Some(sources[0].line),
                snippet: Some(chain_snippet(&sources[0], &sinks[0])),
                severity: Some(if sources.iter().all(|s| s.weak) { lower(rule.severity) } else { rule.severity }),
                detail: Some(format!("Sources: {}. Sinks: {}.", describe(&sources), describe(&sinks))),
                ..Match::default()
            },
            Some(lone_sources[0].0),
        ));
        return findings;
    }

    for (file, hits) in &lone_sources {
        findings.push(to_finding(
            meta("EX-001"),
            Match {
                line: Some(hits[0].line),
                snippet: Some(snip(&hits[0].text)),
                severity: Some(if hits.iter().all(|h| h.weak) { Severity::Low } else { Severity::Medium }),
                detail: Some(format!("Accessed: {}.", describe(hits))),
                ..Match::default()
            },
            Some(file),
        ));
    }
    for (file, hits) in &lone_sinks {
        findings.push(to_finding(
            meta("EX-002"),
            Match {
                line: Some(hits[0].line),
                snippet: Some(snip(&hits[0].text)),
                detail: Some(format!("Destination: {}.", describe(hits))),
                ..Match::default()
            },
            Some(file),
        ));
    }
    findings
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    ["EX-001", "EX-002", "EX-003", "EX-004"]
        .into_iter()
        .map(|id| Rule { applies: Some(applies), ..Rule::new(id) })
        .collect()
});

pub fn engine() -> Engine {
    Engine { id: Category::Exfiltration, title: "Exfiltration", rules: &RULES, skip: None, run: Some(run) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(label: &'static str, lines: Vec<u32>) -> Hit {
        Hit { file: "a.js".into(), line: lines[0], lines, label, text: String::new(), weak: false }
    }

    /// 예전 방식: 모든 쌍을 비교해요.
    fn brute(xs: &[u32], ys: &[u32]) -> Option<u32> {
        xs.iter().flat_map(|x| ys.iter().map(move |y| x.abs_diff(*y))).min()
    }

    #[test]
    fn min_distance_matches_the_pairwise_search() {
        // 작은 의사 난수로 만든 오름차순 목록 (같은 줄이 겹치는 경우 포함).
        let mut seed = 0x2545_F491u32;
        let mut next = move |m: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % m
        };
        for _ in 0..500 {
            let mut list = || {
                let n = 1 + next(8);
                let mut v: Vec<u32> = (0..n).map(|_| 1 + next(60)).collect();
                v.sort_unstable();
                v
            };
            let (a, b) = (list(), list());
            assert_eq!(min_distance(&a, &b), brute(&a, &b), "{a:?} / {b:?}");
        }
        assert_eq!(min_distance(&[], &[3]), None);
    }

    #[test]
    fn nearest_keeps_the_first_closest_pair_and_scales() {
        let a = [hit("env", vec![10, 40]), hit("ssh", vec![22])];
        let b = [hit("fetch", vec![12]), hit("curl", vec![20, 38])];
        let p = nearest(&a, &b).unwrap();
        // 거리 2가 세 번 나와요 (env↔fetch, env↔curl, ssh↔curl) — 먼저 나온 쌍을 골라요.
        assert_eq!((p.distance, p.source.label, p.sink.label), (2, "env", "fetch"));

        // 같은 줄이 5만 번 걸리는 파일: 모든 쌍을 비교하면 25억 번이에요.
        let many: Vec<u32> = (1..=50_000).collect();
        let (a, b) = ([hit("env", many.clone())], [hit("fetch", many)]);
        let started = std::time::Instant::now();
        assert_eq!(nearest(&a, &b).unwrap().distance, 0);
        assert!(started.elapsed().as_secs() < 2);
    }
}
