//! 검사 대상 파일을 읽기 전용으로 모으고 분류해요 (원본 `files.ts`).
//! 여기서는 무엇도 실행하지 않아요. 읽기만 해요.

use super::decode::DecodeHit;
use super::re::{rx, test, Lazy};
use super::supply_chain::PackageJson;
use super::FileKind;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

pub const MAX_FILES: usize = 5000;
/// 파일 하나에서 이 바이트를 넘는 글은 분석하지 않아요.
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 80 * 1024 * 1024;

const SKIP_DIRS: &[&str] =
    &[".git", "node_modules", ".venv", "venv", "__pycache__", ".hg", ".svn", ".tox", ".mypy_cache"];

const LOCK_FILES: &[&str] = &[
    "package-lock.json", "npm-shrinkwrap.json", "yarn.lock", "pnpm-lock.yaml", "bun.lock", "bun.lockb",
    "cargo.lock", "poetry.lock", "uv.lock", "pipfile.lock", "composer.lock", "gemfile.lock", "go.sum",
    "flake.lock",
];

const AGENT_DOC_NAMES: &[&str] = &[
    "skill.md", "agents.md", "agent.md", "claude.md", "gemini.md", ".cursorrules", ".windsurfrules",
    ".clinerules", "copilot-instructions.md", "llms.txt", "llms-full.txt",
];

const MANIFEST_NAMES: &[&str] =
    &["package.json", "setup.py", "setup.cfg", "pyproject.toml", "cargo.toml", "build.rs", "pipfile", "go.mod"];

const CODE_EXT: &[&str] = &[
    ".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx", ".py", ".pyw", ".rb", ".go", ".rs", ".java",
    ".kt", ".php", ".pl", ".lua", ".cs", ".swift", ".c", ".cc", ".cpp", ".h", ".hpp", ".vue", ".svelte",
    ".html", ".htm",
];
const SHELL_EXT: &[&str] = &[".sh", ".bash", ".zsh", ".fish", ".ksh", ".ps1", ".psm1", ".bat", ".cmd", ".mk"];
const SHELL_NAMES: &[&str] =
    &["makefile", "gnumakefile", "dockerfile", "justfile", "containerfile", "rakefile", "procfile"];
const MARKDOWN_EXT: &[&str] = &[".md", ".mdx", ".mdc", ".markdown", ".txt", ".rst", ".adoc"];
/// 확장자 없는 글 파일 (패키지 메타데이터, 라이선스).
const DOC_NAMES: &[&str] = &[
    "pkg-info", "metadata", "readme", "license", "licence", "copying", "notice", "authors", "changelog",
    "changes", "history",
];
const CONFIG_EXT: &[&str] =
    &[".json", ".jsonc", ".json5", ".yaml", ".yml", ".toml", ".ini", ".cfg", ".conf", ".xml", ".env"];

static AGENT_DIR: Lazy = LazyLock::new(|| {
    rx(
        r"(^|\/)(\.claude|\.cursor|\.codex|\.gemini|\.windsurf|\.github\/instructions|skills|commands|agents|prompts|rules)\/",
        "i",
    )
});
static WORKFLOW_PATH: Lazy = LazyLock::new(|| rx(r"(^|\/)\.github\/workflows\/[^/]+\.ya?ml$", "i"));
static CI_PATH: Lazy =
    LazyLock::new(|| rx(r"(^|\/)(\.gitlab-ci|azure-pipelines|bitbucket-pipelines)\.ya?ml$", "i"));
pub static REQUIREMENTS: Lazy = LazyLock::new(|| rx(r"^requirements[\w.-]*\.txt$", ""));
static SHEBANG_CODE: Lazy = LazyLock::new(|| rx(r"\b(node|python\d?|ruby|perl|deno|bun)\b", ""));

/// 검사 대상에서 읽은 파일 하나. 절대 실행하지 않고 읽기만 해요.
#[derive(Debug)]
pub struct ScanFile {
    /// 검사 루트 기준 POSIX 경로.
    pub path: String,
    /// 소문자 파일 이름.
    pub base: String,
    /// 점을 포함한 소문자 확장자 (없으면 빈 문자열).
    pub ext: String,
    pub kind: FileKind,
    /// 에이전트 지침 파일 (SKILL.md, AGENTS.md, CLAUDE.md, .cursorrules …).
    pub is_agent_doc: bool,
    /// 글 내용 (바이너리는 빈 문자열).
    pub content: String,
    /// 줄마다의 바이트 범위. [`ScanFile::lines`]로 읽어요.
    spans: Vec<(usize, usize)>,
    pub size: u64,
    /// 파일 앞부분. 매직 넘버를 볼 때 써요.
    pub head: Vec<u8>,
    pub truncated: bool,
    pub(super) decoded: OnceLock<Vec<DecodeHit>>,
    pub(super) package_json: OnceLock<Option<PackageJson>>,
}

impl ScanFile {
    pub fn line_count(&self) -> usize {
        self.spans.len()
    }

    pub fn line(&self, i: usize) -> &str {
        let (a, b) = self.spans[i];
        &self.content[a..b]
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> + '_ {
        self.spans.iter().map(|(a, b)| &self.content[*a..*b])
    }

    pub fn is_text(&self) -> bool {
        self.kind != FileKind::Binary && self.kind != FileKind::Lock
    }

    pub fn is_doc(&self) -> bool {
        self.kind == FileKind::Markdown
    }

    /// 내용이 결국 실행될 수 있는 파일 (코드, 스크립트, 빌드·CI 정의).
    pub fn is_executable(&self) -> bool {
        matches!(self.kind, FileKind::Code | FileKind::Shell | FileKind::Workflow | FileKind::Manifest)
    }

    pub fn is_js(&self) -> bool {
        matches!(
            self.ext.as_str(),
            ".js" | ".mjs" | ".cjs" | ".jsx" | ".ts" | ".mts" | ".cts" | ".tsx" | ".vue" | ".svelte" | ".html"
                | ".htm"
        )
    }

    pub fn is_python(&self) -> bool {
        self.ext == ".py" || self.ext == ".pyw"
    }
}

fn basename(posix: &str) -> &str {
    posix.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// Node의 `path.extname`: 마지막 점부터. 점이 맨 앞뿐이면 확장자가 없는 거예요.
fn extname(base: &str) -> &str {
    match base.rfind('.') {
        Some(i) if i > 0 && base != ".." => &base[i..],
        _ => "",
    }
}

fn is_agent_doc_path(posix: &str, base: &str, ext: &str) -> bool {
    if AGENT_DOC_NAMES.contains(&base) {
        return true;
    }
    if ext == ".mdc" {
        return true;
    }
    if !MARKDOWN_EXT.contains(&ext) {
        return false;
    }
    test(&AGENT_DIR, posix)
}

pub fn classify(posix: &str, head: &[u8], is_binary: bool) -> (FileKind, bool) {
    let base = basename(posix).to_lowercase();
    let ext = extname(&base);
    if is_binary {
        return (FileKind::Binary, false);
    }
    if LOCK_FILES.contains(&base.as_str()) || ext == ".map" {
        return (FileKind::Lock, false);
    }
    let agent = is_agent_doc_path(posix, &base, ext);
    if test(&WORKFLOW_PATH, posix) || test(&CI_PATH, posix) {
        return (FileKind::Workflow, agent);
    }
    if MANIFEST_NAMES.contains(&base.as_str()) || test(&REQUIREMENTS, &base) {
        return (FileKind::Manifest, agent);
    }
    if agent || MARKDOWN_EXT.contains(&ext) || DOC_NAMES.contains(&base.as_str()) {
        return (FileKind::Markdown, agent);
    }
    if SHELL_EXT.contains(&ext) || SHELL_NAMES.contains(&base.as_str()) {
        return (FileKind::Shell, agent);
    }
    if CODE_EXT.contains(&ext) {
        return (FileKind::Code, agent);
    }
    if CONFIG_EXT.contains(&ext) || base.starts_with(".env") {
        return (FileKind::Config, agent);
    }
    let first = super::text::latin1(&head[..head.len().min(64)]);
    if first.starts_with("#!") {
        let line = first.split('\n').next().unwrap_or("");
        let kind = if test(&SHEBANG_CODE, line) { FileKind::Code } else { FileKind::Shell };
        return (kind, agent);
    }
    (FileKind::Other, agent)
}

fn looks_binary(buf: &[u8]) -> bool {
    buf[..buf.len().min(8192)].contains(&0)
}

fn line_spans(content: &str) -> Vec<(usize, usize)> {
    if content.is_empty() {
        return Vec::new();
    }
    let bytes = content.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            let end = if i > start && bytes[i - 1] == b'\r' { i - 1 } else { i };
            out.push((start, end));
            start = i + 1;
        }
    }
    out.push((start, bytes.len()));
    out
}

/// 메모리의 데이터로 [`ScanFile`]을 만들어요. 로더와 테스트가 같이 써요.
pub fn make_file(rel_path: &str, data: &[u8]) -> ScanFile {
    let mut posix = rel_path.replace(std::path::MAIN_SEPARATOR, "/");
    if let Some(rest) = posix.strip_prefix("./") {
        posix = rest.to_string();
    }
    let binary = looks_binary(data);
    let head = data[..data.len().min(4096)].to_vec();
    let (kind, is_agent_doc) = classify(&posix, &head, binary);
    let truncated = data.len() > MAX_FILE_BYTES;
    let mut content = String::new();
    if !binary {
        content = String::from_utf8_lossy(&data[..data.len().min(MAX_FILE_BYTES)]).into_owned();
        // 파일 맨 앞의 BOM은 정상이라, 잡히지 않게 떼요.
        if content.starts_with('\u{FEFF}') {
            content.drain(..'\u{FEFF}'.len_utf8());
        }
    }
    let base = basename(&posix).to_lowercase();
    let ext = extname(&base).to_string();
    let spans = line_spans(&content);
    ScanFile {
        path: posix,
        base,
        ext,
        kind,
        is_agent_doc,
        content,
        spans,
        size: data.len() as u64,
        head,
        truncated,
        decoded: OnceLock::new(),
        package_json: OnceLock::new(),
    }
}

/// 한도보다 한 바이트 더 읽어서, 잘렸는지 [`make_file`]이 알 수 있게 해요.
fn read_capped(path: &Path) -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    fs::File::open(path)?.take(MAX_FILE_BYTES as u64 + 1).read_to_end(&mut buf)?;
    Ok(buf)
}

/// 읽는 동안 생긴 일. 화면이 사용자 언어로 풀어서 보여 줘요.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoadNotes {
    /// 한도(파일 5000개 / 80MB)에 걸려 나머지를 분석하지 못했어요.
    pub capped: bool,
    /// 따라가지 않은 심볼릭 링크 수.
    pub symlinks: u32,
    /// 2MB를 넘어 앞부분만 분석한 파일 수.
    pub truncated: u32,
    /// 읽지 못해 건너뛴 파일.
    pub unreadable: Vec<String>,
}

impl LoadNotes {
    /// 읽지 못한 부분이 있어요 (한도에 걸림, 큰 파일의 앞부분만 봄, 읽지 못한 파일).
    /// 따라가지 않은 심볼릭 링크는 여기 들지 않아요 — 그건 가져오지도 않는 것이라서요.
    pub fn partial(&self) -> bool {
        self.capped || self.truncated > 0 || !self.unreadable.is_empty()
    }
}

pub struct LoadResult {
    pub files: Vec<ScanFile>,
    pub notes: LoadNotes,
}

/// 원본은 `localeCompare`로 정렬해요. 그 순서(기호 → 숫자 → 글자, 대소문자 무시)를 흉내 내요.
fn name_order(a: &str, b: &str) -> Ordering {
    fn key(c: char) -> (u8, char) {
        let class = if c.is_alphabetic() {
            2
        } else if c.is_numeric() {
            1
        } else {
            0
        };
        (class, c.to_lowercase().next().unwrap_or(c))
    }
    a.chars().map(key).cmp(b.chars().map(key)).then_with(|| b.cmp(a))
}

struct Walk<'a> {
    root: &'a Path,
    files: Vec<ScanFile>,
    notes: LoadNotes,
    total: u64,
}

impl Walk<'_> {
    fn rel(&self, abs: &Path) -> String {
        let rel = abs.strip_prefix(self.root).unwrap_or(abs);
        rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    }

    fn dir(&mut self, dir: &Path) {
        if self.notes.capped {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut entries: Vec<(String, fs::DirEntry)> =
            rd.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e)).collect();
        entries.sort_by(|a, b| name_order(&a.0, &b.0));
        for (name, entry) in entries {
            if self.notes.capped {
                return;
            }
            let abs = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            // 심볼릭 링크는 따라가지 않아요.
            if ft.is_symlink() {
                self.notes.symlinks += 1;
                continue;
            }
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) {
                    self.dir(&abs);
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            if self.files.len() >= MAX_FILES || self.total >= MAX_TOTAL_BYTES {
                self.notes.capped = true;
                return;
            }
            let rel = self.rel(&abs);
            match (fs::symlink_metadata(&abs), read_capped(&abs)) {
                (Ok(meta), Ok(buf)) => {
                    let mut file = make_file(&rel, &buf);
                    file.size = meta.len();
                    file.truncated = meta.len() > MAX_FILE_BYTES as u64;
                    self.total += buf.len() as u64;
                    self.files.push(file);
                }
                _ => self.notes.unreadable.push(rel),
            }
        }
    }
}

/// 폴더를 통째로 읽어요.
pub fn load_directory(root: &Path) -> LoadResult {
    let mut walk = Walk { root, files: Vec::new(), notes: LoadNotes::default(), total: 0 };
    walk.dir(root);
    walk.notes.truncated =
        walk.files.iter().filter(|f| f.truncated && f.kind != FileKind::Binary).count() as u32;
    LoadResult { files: walk.files, notes: walk.notes }
}

/// 스킬 폴더를 **라이브러리가 보는 그대로** 읽어요: 가져오기·설치 때 복사되는 파일
/// ([`crate::fsutil::list_files`])을 빠짐없이 봐요. [`load_directory`]는 원본처럼 `venv` 같은
/// 폴더를 건너뛰지만, 스킬에서는 그 안의 파일도 에이전트에 그대로 설치되니까 함께 검사해요.
pub fn load_skill_dir(root: &Path) -> io::Result<LoadResult> {
    let mut rels = crate::fsutil::list_files(root)?;
    // 원본과 같은 순서 (폴더마다 이름순으로 내려가기).
    rels.sort_by(|a, b| {
        let (mut x, mut y) = (a.split('/'), b.split('/'));
        loop {
            match (x.next(), y.next()) {
                (Some(p), Some(q)) if p == q => continue,
                (Some(p), Some(q)) => return name_order(p, q),
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (None, None) => return Ordering::Equal,
            }
        }
    });
    let mut files = Vec::new();
    let mut notes = LoadNotes::default();
    let mut total = 0u64;
    for rel in rels {
        if files.len() >= MAX_FILES || total >= MAX_TOTAL_BYTES {
            notes.capped = true;
            break;
        }
        let abs = crate::fsutil::join_rel(root, &rel);
        match (fs::metadata(&abs), read_capped(&abs)) {
            (Ok(meta), Ok(buf)) => {
                let mut file = make_file(&rel, &buf);
                file.size = meta.len();
                file.truncated = meta.len() > MAX_FILE_BYTES as u64;
                total += buf.len() as u64;
                files.push(file);
            }
            _ => notes.unreadable.push(rel),
        }
    }
    notes.truncated = files.iter().filter(|f| f.truncated && f.kind != FileKind::Binary).count() as u32;
    Ok(LoadResult { files, notes })
}

/// 파일 하나를 읽어요. `display`는 그 파일이 알려진 경로예요 (`.claude/commands/` 같은
/// 폴더 맥락이 폴더 검사 때와 똑같이 분류에 쓰이도록 남겨 둬요).
pub fn load_single_file(path: &Path, display: Option<&str>) -> io::Result<LoadResult> {
    let meta = fs::symlink_metadata(path)?;
    let buf = read_capped(path)?;
    let shown = display.map(str::to_string).unwrap_or_else(|| path.to_string_lossy().into_owned());
    let mut file = make_file(&context_path(&shown), &buf);
    file.size = meta.len();
    file.truncated = meta.len() > MAX_FILE_BYTES as u64;
    let notes =
        LoadNotes { truncated: u32::from(file.truncated && file.kind != FileKind::Binary), ..Default::default() };
    Ok(LoadResult { files: vec![file], notes })
}

/// 파일 하나의 경로를 분류·표시용으로 다듬어요 (폴더는 남기고, 드라이브 글자와 앞의 `/`는 떼요).
pub fn context_path(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        s.drain(..2);
    }
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    let out = s.trim_start_matches('/');
    if out.is_empty() {
        basename(&p.replace('\\', "/")).to_string()
    } else {
        out.to_string()
    }
}
