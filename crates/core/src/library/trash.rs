use super::{Library, SkillMeta};
use crate::{atomic, fsutil};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashEntry {
    pub id: String,
    pub slug: String,
    pub at: u64,
    library: PathBuf,
    meta: Option<SkillMeta>,
}

fn directory(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        Ok(())
    } else {
        Err(io::Error::other(tr!("올바른 폴더가 아니에요", "Invalid directory")))
    }
}

fn trash_error(e: io::Error) -> String {
    tr!("휴지통 작업 실패 — {e}", "Trash operation failed — {e}")
}

// Allocate exclusively, including when two deletes receive the same timestamp.
fn store(root: &Path, entry: &TrashEntry, src: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(root)?;
    directory(root)?;
    let bucket = root.join(&entry.id);
    fs::create_dir(&bucket)?;
    if let Err(e) = atomic::write_json(&bucket.join("entry.json"), entry)
        .and_then(|_| fs::rename(src, bucket.join("original")))
    {
        let _ = fs::remove_dir_all(bucket);
        return Err(e);
    }
    Ok(bucket)
}

impl Library {
    // On another drive, rename into a sibling folder to preserve hidden files,
    // permissions and links without ever deleting a partially copied source.
    fn trash_root(&self, trash: &Path, local: bool) -> PathBuf {
        if local {
            self.dir.with_file_name(".skills-library-trash")
        } else {
            trash.join("skills")
        }
    }

    // Keep skill entries separate from file backups and removed installations.
    pub fn delete(&self, slug: &str, trash: &Path) -> Result<(), String> {
        Self::check_slug(slug)?;
        let src = self.path(slug);
        directory(&src).map_err(trash_error)?;
        let mut meta = self.meta();
        let mut entry = TrashEntry {
            id: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos().to_string(),
            slug: slug.into(),
            at: fsutil::now_ms(),
            library: self.dir.clone(),
            meta: meta.skills.remove(slug),
        };
        let bucket = match store(&self.trash_root(trash, false), &entry, &src) {
            Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
                entry.id.insert(0, 'v');
                store(&self.trash_root(trash, true), &entry, &src)
            }
            result => result,
        }.map_err(trash_error)?;
        let payload = bucket.join("original");
        if let Err(e) = self.save_meta(&meta) {
            if fs::rename(payload, src).is_ok() {
                let _ = fs::remove_dir_all(bucket);
            }
            return Err(e);
        }
        Ok(())
    }

    fn trash_entry(&self, root: &Path, id: &str) -> Result<TrashEntry, String> {
        let invalid = || tr!("유효한 휴지통 항목이 아니에요", "Invalid trash entry");
        let digits = id.strip_prefix('v').unwrap_or(id);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid());
        }
        directory(root).map_err(trash_error)?;
        let bucket = root.join(id);
        directory(&bucket).map_err(trash_error)?;
        directory(&bucket.join("original")).map_err(trash_error)?;
        let entry: TrashEntry = atomic::read_json(&bucket.join("entry.json")).ok_or_else(invalid)?;
        if entry.id != id || entry.library != self.dir {
            return Err(invalid());
        }
        Self::check_slug(&entry.slug)?;
        Ok(entry)
    }

    pub fn trash_list(&self, trash: &Path) -> Result<Vec<TrashEntry>, String> {
        let mut entries = vec![];
        for local in [false, true] {
            let root = self.trash_root(trash, local);
            if !root.try_exists().map_err(trash_error)? {
                continue;
            }
            directory(&root).map_err(trash_error)?;
            for item in fs::read_dir(&root).map_err(trash_error)? {
                let name = item.map_err(trash_error)?.file_name();
                let id = name.to_string_lossy();
                if id.starts_with('v') == local {
                    if let Ok(entry) = self.trash_entry(&root, &id) {
                        entries.push(entry);
                    }
                }
            }
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.at));
        Ok(entries)
    }

    pub fn restore(&self, trash: &Path, id: &str) -> Result<(), String> {
        let root = self.trash_root(trash, id.starts_with('v'));
        let entry = self.trash_entry(&root, id)?;
        let slug = entry.slug;
        let dest = self.path(&slug);
        match fs::symlink_metadata(&dest) {
            Ok(_) => return Err(tr!("{slug}이(가) 이미 있어요. 이름을 바꾼 후 복원해 주세요.", "{slug} already exists. Rename it before restoring.")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(trash_error(e)),
        }
        let bucket = root.join(id);
        let payload = bucket.join("original");
        fs::rename(&payload, &dest).map_err(trash_error)?;
        if let Err(e) = self.update_meta(|m| {
            m.skills.remove(&slug);
            if let Some(meta) = entry.meta {
                m.skills.insert(slug, meta);
            }
        }) {
            fs::rename(dest, payload).map_err(trash_error)?;
            return Err(e);
        }
        fs::remove_dir_all(bucket).map_err(trash_error)
    }

    pub fn purge(&self, trash: &Path, id: &str) -> Result<(), String> {
        let root = self.trash_root(trash, id.starts_with('v'));
        self.trash_entry(&root, id)?;
        fs::remove_dir_all(root.join(id)).map_err(trash_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;

    #[test]
    fn trash_round_trip() {
        let t = TestDir::new("trash-round-trip");
        let lib = Library::new(t.path().join("lib"));
        let trash = t.path().join("trash");
        lib.create("alpha", "first").unwrap();
        lib.set_meta("alpha", Some(vec!["tag".into()]), Some(true)).unwrap();
        t.write("lib/alpha/.hidden", "keep");
        let meta = lib.meta().skills;
        lib.delete("alpha", &trash).unwrap();
        assert!(!lib.exists("alpha"));
        assert!(lib.meta().skills.is_empty());
        let entry = lib.trash_list(&trash).unwrap().pop().unwrap();
        assert_eq!(entry.slug, "alpha");
        assert!(entry.at > 0);
        lib.restore(&trash, &entry.id).unwrap();
        assert_eq!(lib.meta().skills, meta);
        assert_eq!(fs::read_to_string(lib.path("alpha/.hidden")).unwrap(), "keep");
        assert!(lib.trash_list(&trash).unwrap().is_empty());
    }

    #[test]
    fn restore_from_volume_local_trash() {
        let t = TestDir::new("volume-trash");
        let lib = Library::new(t.path().join("lib"));
        let trash = t.path().join("trash");
        lib.create("alpha", "first").unwrap();
        let entry = TrashEntry {
            id: "v1".into(), slug: "alpha".into(), at: 1,
            library: lib.dir.clone(), meta: None,
        };
        store(&lib.trash_root(&trash, true), &entry, &lib.path("alpha")).unwrap();
        assert_eq!(lib.trash_list(&trash).unwrap()[0].id, "v1");
        lib.restore(&trash, "v1").unwrap();
        assert!(lib.exists("alpha"));
    }

    #[test]
    fn collision_and_scoped_purge() {
        let t = TestDir::new("trash-collision");
        let lib = Library::new(t.path().join("lib"));
        let trash = t.path().join("trash");
        t.write("trash/backup/a", "keep");
        lib.create("alpha", "first").unwrap();
        lib.delete("alpha", &trash).unwrap();
        let id = lib.trash_list(&trash).unwrap()[0].id.clone();
        lib.create("alpha", "second").unwrap();
        assert!(lib.restore(&trash, &id).is_err());
        assert!(fs::read_to_string(lib.path("alpha/SKILL.md")).unwrap().contains("second"));
        lib.delete("alpha", &trash).unwrap();
        assert_eq!(lib.trash_list(&trash).unwrap().len(), 2);
        assert!(lib.purge(&trash, "../backup").is_err());
        assert!(Library::new(t.path().join("other")).purge(&trash, &id).is_err());
        lib.purge(&trash, &id).unwrap();
        assert!(lib.restore(&trash, &id).is_err());
        let remaining = lib.trash_list(&trash).unwrap();
        assert_eq!(remaining.len(), 1);
        lib.restore(&trash, &remaining[0].id).unwrap();
        assert!(t.path().join("trash/backup/a").exists());
    }
}
