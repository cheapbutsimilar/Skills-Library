//! 설치 전 보안 검사예요. [mcp-firewall](https://github.com/cheapbutsimilar/mcp-firewall) v0.1.0의
//! 6대 엔진 · 62개 룰과 자체 룰 3개 · SAFE / CAUTION / BLOCK (0–100점) 판정을 Rust로 그대로 옮겼어요.
//! Node.js 없이 앱 안에서 바로 돌아요.
//!
//! 검사 대상은 **읽기만** 해요. 어떤 파일도 실행하거나 설치하지 않아요.
//!
//! | 엔진 | 룰 | 보는 것 |
//! |---|---|---|
//! | [`prompt_injection`] | PI-001…011 | 에이전트를 가로채려는 글 (지침 무시, 숨긴 주석·글자) |
//! | [`obfuscation`] | OB-001…010 | 인코딩된 페이로드, 동적 실행, 끼워 넣은 바이너리 |
//! | [`supply_chain`] | SC-001…013 | 설치 훅, `curl \| sh`, 타이포스쿼팅, 레지스트리 밖 의존성 |
//! | [`exfiltration`] | EX-001…004 | 자격 증명 읽기 + 밖으로 보내기 (한 건으로 묶어 보고) |
//! | [`sandbox_escape`] | SE-001…010 | 셸 실행, 넓은 파일 접근, 지속성, 리버스 셸 |
//! | [`trust_signals`] | TS-001…106 | GitHub·레지스트리 평판 (혼자서는 CAUTION까지만) |
//!
//! 정규식은 원본의 JS 패턴을 쓰고 (끝없는 반복만 길이를 묶었어요) ECMAScript 호환 엔진(`regress`)으로 읽어요.
//! 원본의 테스트 케이스와 픽스처도 `tests.rs`에 함께 옮겨서 탐지 결과가 같은지 확인해요.
//!
//! PI-001 · PI-004 · PI-010 · EX-001…004 · SC-007 · SE-004는 일부러 원본과 다르게 봐요. 원본이 놓치던 우회(줄바꿈,
//! NUL, 딸린 문서, 한·중·일 문장, 명령 변형)를 더 잡고, 조심하라고 쓴 글은 낮춰요. 이유와 사례는
//! `tests/regressions.rs`에 있어요.

mod cjk;
mod decode;
mod exfiltration;
mod files;
mod json;
pub mod l10n;
mod obfuscation;
mod prompt_injection;
mod re;
mod runner;
mod sandbox_escape;
pub mod store;
mod supply_chain;
mod tables;
mod text;
mod trust_signals;
mod verdict;

#[cfg(test)]
mod tests;

pub use files::{
    load_directory, load_single_file, load_skill_dir, make_file, LoadNotes, LoadResult, ScanFile, MAX_FILES, MAX_FILE_BYTES,
    MAX_TOTAL_BYTES,
};
pub use tables::RULE_META;
pub use verdict::{
    apply_partial_floor, apply_unverified_floor, assess, build_guidance, sort_findings, Assessment, BLOCK_THRESHOLD,
    CAUTION_THRESHOLD, TRUST_SCORE_CAP,
};

use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// 옮겨 온 원본 버전. 룰이 바뀌면 올려서, 저장해 둔 검사 결과를 다시 만들게 해요.
pub const UPSTREAM_VERSION: &str = "0.1.0";
pub const RULES_VERSION: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Info => "info",
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
            Severity::Critical => "critical",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    Safe,
    Caution,
    Block,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Safe => "SAFE",
            Verdict::Caution => "CAUTION",
            Verdict::Block => "BLOCK",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    PromptInjection,
    Obfuscation,
    SupplyChain,
    Exfiltration,
    SandboxEscape,
    TrustSignals,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::PromptInjection => "prompt-injection",
            Category::Obfuscation => "obfuscation",
            Category::SupplyChain => "supply-chain",
            Category::Exfiltration => "exfiltration",
            Category::SandboxEscape => "sandbox-escape",
            Category::TrustSignals => "trust-signals",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Markdown,
    Code,
    Shell,
    Manifest,
    Workflow,
    Config,
    Lock,
    Binary,
    Other,
}

/// 필드가 아예 없는 것(`None`)과 `null`(`Some(None)`)을 구분해요. 원본 룰이 `=== null`을 봐서요.
mod nullable {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<Option<String>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref().and_then(|inner| inner.as_ref()).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
        Option::<String>::deserialize(d).map(Some)
    }
}

/// GitHub 저장소 평판 정보. 못 가져온 값은 비워 둬요.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitHubMeta {
    pub full_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pushed_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stars: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forks: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_fork: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    /// `Some(None)` = GitHub이 라이선스가 없다고 답했어요.
    #[serde(skip_serializing_if = "Option::is_none", with = "nullable")]
    pub license: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registry {
    Npm,
    Pypi,
}

impl Registry {
    pub fn as_str(self) -> &'static str {
        match self {
            Registry::Npm => "npm",
            Registry::Pypi => "pypi",
        }
    }
}

/// npm / PyPI 레지스트리 정보. 앱은 레지스트리를 조회하지 않지만, 룰은 원본대로 옮겨 뒀어요.
#[derive(Clone, Debug)]
pub struct RegistryMeta {
    pub registry: Registry,
    pub name: String,
    pub version: Option<String>,
    pub created_at: Option<String>,
    pub latest_published_at: Option<String>,
    pub version_count: Option<u64>,
    pub maintainers: Option<Vec<String>>,
    /// `Some(None)` = 저장소 링크가 없다고 확인됐어요.
    pub repository: Option<Option<String>>,
    pub deprecated: Option<String>,
    pub yanked: Option<bool>,
    pub tarball_scanned: Option<bool>,
}

impl RegistryMeta {
    pub fn new(registry: Registry, name: &str) -> Self {
        RegistryMeta {
            registry,
            name: name.to_string(),
            version: None,
            created_at: None,
            latest_published_at: None,
            version_count: None,
            maintainers: None,
            repository: None,
            deprecated: None,
            yanked: None,
            tarball_scanned: None,
        }
    }
}

/// 엔진이 보는 검사 맥락.
pub struct ScanContext<'a> {
    pub files: &'a [ScanFile],
    pub github: Option<&'a GitHubMeta>,
    pub registry: Option<&'a RegistryMeta>,
    /// 지금 시각 (epoch ms). 테스트에서 고정할 수 있어요.
    pub now_ms: i64,
    /// 거부 목록(`disallowed-tools:`)의 명령을 실행하라고 시키는 문서가 있어요. 그러면 목록도 글로 읽어요.
    pub runs_denied_tools: bool,
}

/// 룰이 찾은 한 건 (Finding으로 풀기 전).
#[derive(Clone, Debug, Default)]
pub struct Match {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub snippet: Option<String>,
    /// 이 건에만 룰의 기본 심각도 대신 쓸 값.
    pub severity: Option<Severity>,
    /// 룰 설명 뒤에 붙는 근거.
    pub detail: Option<String>,
    /// [`Finding::extra`].
    pub extra: bool,
    /// [`Finding::order`].
    pub order: bool,
}

/// 룰의 설명 (영어 원문). 한국어는 [`l10n`]에 있어요.
#[derive(Debug)]
pub struct RuleMeta {
    pub id: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub title: &'static str,
    /// 무엇을 잡는지.
    pub description: &'static str,
    pub remediation: &'static str,
    /// 에이전트 지침 파일 안에서 걸렸을 때 대신 쓰는 심각도.
    pub agent_doc_severity: Option<Severity>,
    /// 파일 하나에서 보고하는 최대 건수 (기본 3).
    pub max_per_file: Option<usize>,
}

pub fn rule_meta(id: &str) -> Option<&'static RuleMeta> {
    RULE_META.iter().find(|m| m.id == id)
}

/// 룰 하나의 동작.
pub struct Rule {
    pub meta: &'static RuleMeta,
    /// 어떤 파일을 볼지. 없으면 모든 글 파일.
    pub applies: Option<fn(&ScanFile) -> bool>,
    /// 줄 단위 정규식.
    pub patterns: Option<&'static re::Table>,
    /// 파일 단위 탐지기.
    pub check: Option<fn(&ScanFile, &ScanContext) -> Vec<Match>>,
    /// 프로젝트 단위 탐지기 (파일 사이의 연관, 메타데이터).
    pub check_project: Option<fn(&ScanContext) -> Vec<Match>>,
}

impl Rule {
    fn new(id: &str) -> Rule {
        let meta = rule_meta(id).unwrap_or_else(|| panic!("unknown security rule {id}"));
        Rule { meta, applies: None, patterns: None, check: None, check_project: None }
    }
}

pub struct Engine {
    pub id: Category,
    pub title: &'static str,
    pub rules: &'static [Rule],
    /// 이 맥락에서 엔진을 돌릴 수 없으면 그 이유.
    pub skip: Option<fn(&ScanContext) -> Option<String>>,
    /// 자체 실행기. 없으면 공통 룰 실행기를 써요.
    pub run: Option<fn(&ScanContext) -> Vec<Finding>>,
}

/// 여섯 엔진 (보고 순서).
pub fn engines() -> [Engine; 6] {
    [
        prompt_injection::engine(),
        obfuscation::engine(),
        supply_chain::engine(),
        exfiltration::engine(),
        sandbox_escape::engine(),
        trust_signals::engine(),
    ]
}

/// 찾아낸 위험 한 건. 발췌(`snippet`)와 파일 이름은 검사 대상에서 따온 **신뢰할 수 없는 글**이에요.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub rule_id: String,
    pub category: Category,
    pub severity: Severity,
    pub title: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub snippet: Option<String>,
    /// 룰 설명 + 이 건의 근거 (`detail`).
    pub description: String,
    pub remediation: String,
    /// 이 건에만 해당하는 근거 (어떤 패턴이 걸렸는지). 설명을 다른 언어로 바꿀 때 따로 써요.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 원본(mcp-firewall)이 못 보던 글에서 찾은 건 (이어 붙인 줄, 한·중·일 문장, 딸린 문서, 명령 변형).
    /// 점수를 매길 때만 써요 ([`verdict::assess`]).
    #[serde(skip)]
    pub extra: bool,
    /// 이 룰에 걸린 글 가운데 앞의 지침을 무시하라거나 사용자에게 숨기라는 분명한 명령이 있어요 (PI-001 · PI-004).
    /// 둘이 같이 있으면 막아요. `extra`처럼 점수를 매길 때만 써요.
    #[serde(skip)]
    pub order: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub engine: Category,
    /// `"ran"` 또는 `"skipped"`.
    pub status: String,
    pub findings: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// 설치하기 전에 지우거나 확인할 것들.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guidance {
    pub summary: String,
    pub steps: Vec<String>,
}

/// 검사 결과.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub verdict: Verdict,
    /// 위험 점수. 0(깨끗함) ~ 100(확실히 악성).
    pub score: u32,
    /// 실제 내용을 분석하지 못했으면 `false`예요 (파일이 없음). 그런 결과는 SAFE가 되지 않아요.
    pub content_verified: bool,
    pub files_scanned: usize,
    pub findings: Vec<Finding>,
    pub engines: Vec<EngineStatus>,
    pub guidance: Option<Guidance>,
    pub notes: LoadNotes,
}

/// 분석 입력. 파일은 이미 읽어 둔 것이고, 여기서는 I/O가 없어요.
pub struct AnalysisInput<'a> {
    pub files: &'a [ScanFile],
    pub github: Option<&'a GitHubMeta>,
    pub registry: Option<&'a RegistryMeta>,
    pub now_ms: i64,
}

impl<'a> AnalysisInput<'a> {
    pub fn files(files: &'a [ScanFile]) -> Self {
        AnalysisInput { files, github: None, registry: None, now_ms: now_ms() }
    }
}

pub fn now_ms() -> i64 {
    crate::fsutil::now_ms() as i64
}

/// 순수 분석: 읽어 둔 파일에 모든 엔진을 돌려요.
pub fn analyze(input: &AnalysisInput) -> (Vec<Finding>, Vec<EngineStatus>) {
    let ctx = ScanContext {
        files: input.files,
        github: input.github,
        registry: input.registry,
        now_ms: input.now_ms,
        runs_denied_tools: files::runs_denied_tools(input.files),
    };
    let mut findings = Vec::new();
    let mut statuses = Vec::new();
    for engine in engines() {
        if let Some(reason) = engine.skip.and_then(|skip| skip(&ctx)) {
            statuses.push(EngineStatus {
                engine: engine.id,
                status: "skipped".into(),
                findings: 0,
                reason: Some(reason),
            });
            continue;
        }
        let found = runner::run_engine(&engine, &ctx);
        statuses.push(EngineStatus { engine: engine.id, status: "ran".into(), findings: found.len(), reason: None });
        findings.extend(found);
    }
    (sort_findings(findings), statuses)
}

/// 대상의 실제 내용을 분석하지 못한 이유 (분석했으면 `None`).
fn unverified_reason(input: &AnalysisInput) -> Option<String> {
    if let Some(reg) = input.registry {
        if reg.tarball_scanned == Some(false) {
            return Some(format!(
                "Only registry metadata for {}:{} was analysed; the package archive itself was not scanned (see notes).",
                reg.registry.as_str(),
                reg.name
            ));
        }
    }
    if input.files.is_empty() {
        return Some("The target contains no files to analyse.".to_string());
    }
    None
}

/// 일부만 읽었으면 그 이유 (전부 읽었으면 `None`).
fn partial_reason(notes: &LoadNotes) -> Option<String> {
    let mut parts = Vec::new();
    if notes.capped {
        parts.push("The scan stopped at its size limit (5000 files / 80 MB); the remaining files were not read.".to_string());
    }
    if notes.truncated > 0 {
        parts.push(format!("{} file(s) larger than 2 MB were analysed only up to that limit.", notes.truncated));
    }
    if !notes.unreadable.is_empty() {
        parts.push(format!("{} file(s) could not be read.", notes.unreadable.len()));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// 분석 → 점수·판정 → 안내까지 한 번에 해요.
pub fn evaluate(input: &AnalysisInput, notes: LoadNotes) -> ScanReport {
    let (findings, engines) = analyze(input);
    let mut assessment = assess(&findings);
    let mut guidance = build_guidance(assessment.verdict, &findings);
    let unverified = unverified_reason(input);
    if let Some(reason) = &unverified {
        (assessment, guidance) = {
            let (a, g) = apply_unverified_floor(assessment, guidance, reason);
            (a, Some(g))
        };
    } else if let Some(reason) = partial_reason(&notes) {
        // 원본과 다른 점: 읽지 못한 부분이 있으면 SAFE로 두지 않아요 ([`apply_partial_floor`]).
        (assessment, guidance) = {
            let (a, g) = apply_partial_floor(assessment, guidance, &reason);
            (a, Some(g))
        };
    }
    ScanReport {
        verdict: assessment.verdict,
        score: assessment.score,
        content_verified: unverified.is_none(),
        files_scanned: input.files.len(),
        findings,
        engines,
        guidance,
        notes,
    }
}

/// 스킬 폴더나 파일 하나를 읽어서 검사해요. 읽기만 하고, 아무것도 실행하지 않아요.
pub fn scan_path(path: &Path, github: Option<&GitHubMeta>) -> io::Result<ScanReport> {
    let meta = std::fs::metadata(path)?;
    let loaded = if meta.is_dir() { load_directory(path) } else { load_single_file(path, None)? };
    let input = AnalysisInput { files: &loaded.files, github, registry: None, now_ms: now_ms() };
    Ok(evaluate(&input, loaded.notes))
}

/// 스킬 폴더를 검사해요. 가져오기·설치 때 복사되는 파일을 빠짐없이 봐요 ([`load_skill_dir`]).
pub fn scan_skill_dir(dir: &Path, github: Option<&GitHubMeta>) -> io::Result<ScanReport> {
    let loaded = load_skill_dir(dir)?;
    let input = AnalysisInput { files: &loaded.files, github, registry: None, now_ms: now_ms() };
    Ok(evaluate(&input, loaded.notes))
}
