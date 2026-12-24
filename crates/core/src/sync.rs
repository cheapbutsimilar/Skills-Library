//! 설치 기록(manifest)과 동기화 상태.
//!
//! 설치할 때 내용 해시를 적어 두면, 나중에 라이브러리·설치본 중 어느 쪽이 바뀌었는지 알 수 있어요.

use crate::library::read_skill_dir;
use crate::{diff, fsutil};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub hash: String,
    pub at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Manifest {
    pub v: u32,
    /// 대상 id → 스킬 폴더 이름 → 마지막으로 설치(또는 내보내기)한 내용
    pub installs: BTreeMap<String, BTreeMap<String, Record>>,
    /// 이미 알린 "새 외부 스킬" (`대상id/폴더`)
    pub notified: BTreeSet<String>,
    /// 첫 검사를 마쳤는지 (첫 실행 때 이미 있던 스킬로 알림을 쏟아내지 않게)
    pub notified_init: bool,
}

impl Default for Manifest {
    fn default() -> Self {
        Manifest { v: 1, installs: BTreeMap::new(), notified: BTreeSet::new(), notified_init: false }
    }
}

impl Manifest {
    pub fn get(&self, target: &str, slug: &str) -> Option<&Record> {
        self.installs.get(target).and_then(|m| m.get(slug))
    }

    /// 바뀌었으면 true
    pub fn set(&mut self, target: &str, slug: &str, hash: &str, at: u64) -> bool {
        let m = self.installs.entry(target.into()).or_default();
        if m.get(slug).map(|r| r.hash.as_str()) == Some(hash) {
            return false;
        }
        m.insert(slug.into(), Record { hash: hash.into(), at });
        true
    }

    pub fn remove(&mut self, target: &str, slug: &str) -> bool {
        let changed = self.installs.get_mut(target).map(|m| m.remove(slug).is_some()).unwrap_or(false);
        if self.installs.get(target).is_some_and(|m| m.is_empty()) {
            self.installs.remove(target);
        }
        changed
    }

    pub fn remove_target(&mut self, target: &str) {
        self.installs.remove(target);
        let prefix = format!("{target}/");
        self.notified.retain(|k| !k.starts_with(&prefix));
    }

    pub fn targets_with(&self, slug: &str) -> Vec<String> {
        self.installs.iter().filter(|(_, m)| m.contains_key(slug)).map(|(t, _)| t.clone()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// 설치 위치에 없어요
    NotInstalled,
    /// 라이브러리와 같아요
    Synced,
    /// 라이브러리가 바뀌었어요 → 업데이트
    LibraryNewer,
    /// 설치 위치에서 누가 고쳤어요 → 설치본으로 갱신 또는 라이브러리로 되돌리기
    TargetModified,
    /// 양쪽 다 바뀌었어요
    Conflict,
    /// 이름만 같은, 이 앱이 설치하지 않은 다른 내용이에요
    Foreign,
}

impl Status {
    pub fn installed(self) -> bool {
        !matches!(self, Status::NotInstalled)
    }
    pub fn needs_attention(self) -> bool {
        matches!(self, Status::TargetModified | Status::Conflict | Status::Foreign)
    }
}

pub fn status(lib_hash: &str, target_hash: Option<&str>, record: Option<&str>) -> Status {
    match (target_hash, record) {
        (None, _) => Status::NotInstalled,
        (Some(t), _) if t == lib_hash => Status::Synced,
        (Some(t), Some(r)) if t == r => Status::LibraryNewer,
        (Some(_), Some(r)) if r == lib_hash => Status::TargetModified,
        (Some(_), Some(_)) => Status::Conflict,
        (Some(_), None) => Status::Foreign,
    }
}

/// Claude 앱처럼 내보내기만 하는 곳: 내보낸 뒤 라이브러리가 바뀌었는지만 봐요.
pub fn export_status(lib_hash: &str, record: Option<&str>) -> Status {
    match record {
        None => Status::NotInstalled,
        Some(r) if r == lib_hash => Status::Synced,
        Some(_) => Status::LibraryNewer,
    }
}

/// 한쪽(라이브러리 또는 설치본)의 가벼운 요약. 비교를 열지 않아도 방향을 판단할 수 있게 보여줘요.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    /// 가장 최근에 고친 파일의 수정 시각 (epoch ms). 설치·가져오기는 수정 시각을 그대로 복사해서 양쪽을 비교할 수 있어요.
    pub updated: u64,
    pub files: usize,
    /// 텍스트 파일 줄 수 합계
    pub lines: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl Side {
    pub fn read(dir: &Path) -> Side {
        let stats = fsutil::dir_stats(dir);
        let lines = fsutil::list_files(dir)
            .unwrap_or_default()
            .iter()
            .filter_map(|rel| diff::read_text(&fsutil::join_rel(dir, rel)))
            .map(|s| s.lines().count())
            .sum();
        let version = read_skill_dir(dir).0.version();
        Side { updated: stats.updated, files: stats.files, lines, version }
    }

    fn smaller_than(&self, other: &Side) -> bool {
        self.lines < other.lines || self.files < other.files
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Newer {
    Installed,
    Library,
    /// 수정 시각만으로는 알 수 없어요
    Unknown,
}

/// 확인이 필요한 설치본이 라이브러리와 어떻게 다른지.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drift {
    pub library: Side,
    pub installed: Side,
    pub newer: Newer,
    /// 라이브러리 → 설치본으로 덮으면 더 최신 내용이 사라지거나 줄·파일이 줄어요
    pub rollback: bool,
    /// 설치본 → 라이브러리로 덮으면 더 최신 내용이 사라지거나 줄·파일이 줄어요
    pub pull_rollback: bool,
}

/// 이보다 가까운 수정 시각은 같다고 봐요 (FAT·exFAT은 2초 단위로 적어요).
const SAME_TIME_MS: u64 = 2000;

fn newer(st: Status, library: &Side, installed: &Side) -> Newer {
    let (l, i) = (library.updated, installed.updated);
    if l == 0 || i == 0 || l.abs_diff(i) <= SAME_TIME_MS {
        Newer::Unknown
    } else if i > l {
        Newer::Installed
    } else if st == Status::TargetModified {
        // 설치한 뒤 바뀐 건 설치본뿐인데 시각은 라이브러리가 뒤예요 (파일을 지웠거나 옛 시각으로 풀렸을 때).
        // 서로 어긋나니 라이브러리가 더 최신이라고 하지 않아요.
        Newer::Unknown
    } else {
        Newer::Library
    }
}

pub fn drift(st: Status, library: Side, installed: Side) -> Drift {
    let newer = newer(st, &library, &installed);
    Drift {
        rollback: newer == Newer::Installed || library.smaller_than(&installed),
        pull_rollback: newer == Newer::Library || installed.smaller_than(&library),
        newer,
        library,
        installed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;

    fn side(updated: u64, lines: usize, files: usize) -> Side {
        Side { updated, lines, files, version: None }
    }

    #[test]
    fn newer_side_and_rollback() {
        use Newer::*;
        use Status::*;
        const T: u64 = 1_700_000_000_000;
        const H: u64 = 3_600_000;
        // (상태, 라이브러리, 설치본) → (더 최신, 되돌리면 롤백, 가져오면 롤백)
        for (st, l, i, want) in [
            // 실제 사고: 라이브러리 v0.1(51줄) ↔ 설치본 v0.3(140줄)
            (TargetModified, side(T, 51, 1), side(T + 3 * H, 140, 1), (Installed, true, false)),
            // 더 최신이지만 짧아진 설치본: 어느 방향이든 확인해요
            (TargetModified, side(T, 51, 1), side(T + H, 40, 1), (Installed, true, true)),
            (Conflict, side(T + H, 60, 1), side(T, 51, 1), (Library, false, true)),
            // 라이브러리가 더 최신이어도 줄이나 파일이 줄면 확인해요
            (Conflict, side(T + H, 40, 1), side(T, 51, 1), (Library, true, true)),
            (Foreign, side(T + H, 60, 1), side(T, 51, 2), (Library, true, true)),
            // 시각이 같거나 모르거나 설치 기록과 어긋나면 단정하지 않아요
            (Foreign, side(T, 51, 1), side(T + SAME_TIME_MS, 51, 1), (Unknown, false, false)),
            (Foreign, side(0, 51, 1), side(T, 51, 1), (Unknown, false, false)),
            (TargetModified, side(T + H, 51, 1), side(T, 51, 1), (Unknown, false, false)),
        ] {
            let d = drift(st, l, i);
            assert_eq!((d.newer, d.rollback, d.pull_rollback), want, "{d:?}");
        }
    }

    #[test]
    fn side_summary() {
        let t = TestDir::new("side");
        t.write("s/SKILL.md", "---\nname: s\nmetadata:\n  version: v0.3\n---\nbody\n");
        t.write("s/notes.md", "a\nb");
        t.write("s/bin.dat", "\0\n\n\n");
        let s = Side::read(&t.path().join("s"));
        assert_eq!((s.files, s.lines, s.version.as_deref()), (3, 8, Some("0.3")));
        assert!(s.updated > 0);
    }

    #[test]
    fn status_table() {
        assert_eq!(status("L", None, None), Status::NotInstalled);
        assert_eq!(status("L", Some("L"), None), Status::Synced);
        assert_eq!(status("L", Some("L"), Some("old")), Status::Synced);
        assert_eq!(status("L", Some("R"), Some("R")), Status::LibraryNewer);
        assert_eq!(status("L", Some("T"), Some("L")), Status::TargetModified);
        assert_eq!(status("L", Some("T"), Some("R")), Status::Conflict);
        assert_eq!(status("L", Some("T"), None), Status::Foreign);
        assert_eq!(export_status("L", Some("old")), Status::LibraryNewer);
    }

    #[test]
    fn manifest_set_remove() {
        let mut m = Manifest::default();
        assert!(m.set("t", "s", "h", 1));
        assert!(!m.set("t", "s", "h", 2));
        assert_eq!(m.targets_with("s"), vec!["t".to_string()]);
        assert!(m.remove("t", "s"));
        assert!(m.installs.is_empty());
    }
}
