//! 보관(archive): 안 쓰는 스킬을 지우지 않고 치워 둬요. 언제든 되돌릴 수 있어요.
//!
//! # 무엇을 하나요
//!
//! - **라이브러리 원본**: `<library>/<slug>/` → `<library>/_archive/<slug>/`로 **옮겨요** (복사·삭제가 아니에요).
//!   라이브러리 폴더 안이라서 Git·클라우드 드라이브로 라이브러리를 맞추고 있으면 보관본도 같이 따라가요.
//!   `_archive`는 스킬 목록·설치·공유·정리 어디에도 나오지 않아요 ([`Library::slugs`]가 빼요).
//! - **태그·즐겨찾기**: `.skills-library.json`의 `archived`로 옮겨 두고, 복원할 때 되돌려요.
//!
//! # 설치본은 어떻게 하나요 (안전한 쪽)
//!
//! 보관의 목적은 컨텍스트 고정비를 줄이는 거라서 설치본도 치워야 해요. 다만 남의 것을 건드리지 않도록
//! 라이브러리에서 지울 때와 같은 규칙을 써요 ([`ops::removable_installs`]):
//!
//! - **이 앱이 설치했고 그 뒤로 바뀌지 않은 설치본만** 앱 휴지통으로 옮겨요 (지우지 않아요).
//!   어느 설치 위치에서 치웠는지 적어 두고, 복원할 때 그 위치에 다시 설치해요.
//! - 설치 위치에서 **따로 고친 설치본·이 앱이 설치하지 않은 같은 이름의 스킬은 그대로 둬요.**
//!   그런 곳은 결과의 `kept`로 알려줘요 — 그 에이전트에서는 스킬이 계속 실려요.
//! - 꺼진 설치 위치는 건드리지 않아요.
//! - Claude 앱(claude.ai·데스크톱)에 올린 ZIP은 이 앱이 지울 수 없어요. 직접 지워야 해요.
//!
//! 복원할 때는 **비어 있는 곳에만** 다시 설치해요. 그 사이 같은 이름의 스킬이 생긴 곳은 덮어쓰지 않아요.

use crate::health::context_cost::{self, Cost};
use crate::library::{read_skill_dir, ArchivedMeta, Library};
use crate::ops::{self, Ctx};
use crate::snapshot::Resolved;
use crate::sync::Status;
use crate::targets::CLAUDE_APP;
use crate::fsutil;
use serde::Serialize;
use std::fs;

/// 보관 폴더에 있는 스킬 하나.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivedSkill {
    pub slug: String,
    pub name: String,
    pub description: String,
    /// 보관한 시각 (모르면 0 — 폴더를 손으로 옮겨 넣은 경우)
    pub at: u64,
    pub files: usize,
    pub bytes: u64,
    /// 보관해서 아끼고 있는 고정비 (추정)
    pub cost: Cost,
    /// 복원하면 다시 설치할 설치 위치 id
    pub uninstalled: Vec<String>,
}

/// 보관 결과.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Archived {
    pub slug: String,
    /// 설치본을 휴지통으로 옮긴 설치 위치 이름
    pub uninstalled: Vec<String>,
    /// 따로 바뀌어서 그대로 둔 설치 위치 이름 (거기서는 스킬이 계속 실려요)
    pub kept: Vec<String>,
    pub errors: Vec<String>,
}

/// 복원 결과.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub slug: String,
    /// 다시 설치한 설치 위치 이름
    pub reinstalled: Vec<String>,
    pub errors: Vec<String>,
}

/// 스킬을 보관해요. 라이브러리 원본을 먼저 옮기고, 그다음 안전한 설치본만 치워요.
pub fn archive(ctx: &mut Ctx, slug: &str, targets: &[Resolved]) -> Result<Archived, String> {
    Library::check_slug(slug)?;
    let src = ctx.lib.path(slug);
    if !src.is_dir() {
        return Err(tr!("라이브러리에 그 스킬이 없어요", "That skill is not in the library"));
    }
    // 원본이 있는 동안에 어느 설치본을 치울 수 있는지 정해 둬요.
    let removable = ops::removable_installs(ctx, slug, targets);
    let kept: Vec<String> = targets
        .iter()
        .filter(|r| r.target.enabled && !removable.iter().any(|x| x.target.id == r.target.id))
        .filter(|r| {
            let d = r.dir.join(slug);
            d.exists() || fs::symlink_metadata(&d).is_ok()
        })
        .map(|r| r.target.name.clone())
        .collect();

    let root = ctx.lib.archive_root();
    let dst = root.join(slug);
    fs::create_dir_all(&root).map_err(|e| tr!("보관 폴더를 만들지 못했어요 — {e}", "Could not create the archive folder — {e}"))?;
    if dst.exists() || fs::symlink_metadata(&dst).is_ok() {
        // 같은 이름으로 전에 보관한 게 있으면 휴지통으로 밀어내요 (지우지 않아요).
        fsutil::move_to_trash(&dst, ctx.trash, &format!("archive-{slug}-replaced"))
            .map_err(|e| tr!("전에 보관한 {slug}을(를) 옮기지 못했어요 — {e}", "Could not move the earlier archived {slug} — {e}"))?;
    }
    fs::rename(&src, &dst).map_err(|e| tr!("보관하지 못했어요 — {e}", "Could not archive — {e}"))?;

    let mut out = Archived { slug: slug.into(), kept, ..Default::default() };
    let mut ids = Vec::new();
    for r in &removable {
        match ops::uninstall(ctx, slug, r) {
            Ok(()) => {
                ids.push(r.target.id.clone());
                out.uninstalled.push(r.target.name.clone());
            }
            Err(e) => out.errors.push(e),
        }
    }
    ctx.man.remove(CLAUDE_APP, slug);
    let at = fsutil::now_ms();
    if let Err(e) = ctx.lib.update_meta(|m| {
        let meta = m.skills.remove(slug).unwrap_or_default();
        m.archived.insert(slug.into(), ArchivedMeta { at, meta, uninstalled: ids });
    }) {
        out.errors.push(e);
    }
    Ok(out)
}

/// 보관한 스킬을 라이브러리로 되돌리고, 보관할 때 치운 설치 위치 중 비어 있는 곳에 다시 설치해요.
pub fn unarchive(ctx: &mut Ctx, slug: &str, targets: &[Resolved]) -> Result<Restored, String> {
    Library::check_slug(slug)?;
    let src = ctx.lib.archive_root().join(slug);
    if !src.is_dir() {
        return Err(tr!("보관한 스킬 중에 {slug}이(가) 없어요", "There is no archived skill named {slug}"));
    }
    if ctx.lib.exists(slug) {
        return Err(tr!(
            "라이브러리에 {slug}이(가) 이미 있어요 — 그 스킬의 이름을 바꾸거나 지운 뒤 복원해 주세요",
            "{slug} already exists in the library — rename or delete that skill first, then restore"
        ));
    }
    fs::rename(&src, ctx.lib.path(slug)).map_err(|e| tr!("복원하지 못했어요 — {e}", "Could not restore — {e}"))?;

    let mut out = Restored { slug: slug.into(), ..Default::default() };
    let mut rec = ArchivedMeta::default();
    if let Err(e) = ctx.lib.update_meta(|m| {
        if let Some(a) = m.archived.remove(slug) {
            rec = a;
        }
        m.skills.insert(slug.into(), rec.meta.clone());
    }) {
        out.errors.push(e);
    }
    for id in &rec.uninstalled {
        let Some(r) = targets.iter().find(|r| &r.target.id == id && r.target.enabled) else { continue };
        // 그 사이 같은 이름의 스킬이 생긴 곳은 덮어쓰지 않아요.
        match ops::current_status(ctx, slug, r) {
            Ok(Status::NotInstalled) => match ops::install(ctx, slug, r) {
                Ok(()) => out.reinstalled.push(r.target.name.clone()),
                Err(e) => out.errors.push(e),
            },
            Ok(_) => {}
            Err(e) => out.errors.push(e),
        }
    }
    // 보관 폴더가 비었으면 치워요 (비어 있지 않으면 실패하고, 그건 괜찮아요).
    let _ = fs::remove_dir(ctx.lib.archive_root());
    Ok(out)
}

/// 보관한 스킬 목록 (이름순).
pub fn list(lib: &Library) -> Vec<ArchivedSkill> {
    let meta = lib.meta();
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(lib.archive_root()) else { return out };
    for e in rd.flatten() {
        let slug = e.file_name().to_string_lossy().to_string();
        if slug.starts_with('.') || fsutil::is_ignored(&slug) || !e.path().is_dir() {
            continue;
        }
        let dir = e.path();
        let (p, _, _) = read_skill_dir(&dir);
        let st = fsutil::dir_stats(&dir);
        let rec = meta.archived.get(&slug).cloned().unwrap_or_default();
        let name = if p.name.is_empty() { slug.clone() } else { p.name };
        out.push(ArchivedSkill {
            cost: context_cost::skill_cost(&name, &p.description),
            name,
            description: p.description,
            at: rec.at,
            files: st.files,
            bytes: st.bytes,
            uninstalled: rec.uninstalled,
            slug,
        });
    }
    out.sort_by(|a, b| a.slug.cmp(&b.slug));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;
    use crate::snapshot::{build, resolve};
    use crate::sync::Manifest;
    use crate::targets::{builtin_targets, Env};
    use std::path::PathBuf;

    struct World {
        t: TestDir,
        lib: Library,
        man: Manifest,
        targets: Vec<Resolved>,
        env: Env,
        trash: PathBuf,
    }

    fn world() -> World {
        let t = TestDir::new("archive");
        let env = Env { home: t.path().join("home"), codex_home: None };
        let targets = resolve(&builtin_targets(), &env);
        let lib = Library::new(t.path().join("lib"));
        lib.create("alpha", "알파 스킬이에요. 알파가 필요할 때 써요.").unwrap();
        lib.create("beta", "베타 스킬이에요. 베타가 필요할 때 써요.").unwrap();
        let trash = t.path().join("trash");
        World { t, lib, man: Manifest::default(), targets, env, trash }
    }

    impl World {
        fn ctx(&mut self) -> Ctx<'_> {
            Ctx { lib: &self.lib, trash: &self.trash, man: &mut self.man }
        }
        fn installed(&self, rel: &str) -> bool {
            self.env.home.join(rel).join("SKILL.md").is_file()
        }
        fn in_trash(&self, needle: &str) -> bool {
            fs::read_dir(&self.trash).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().contains(needle))).unwrap_or(false)
        }
    }

    #[test]
    fn archive_moves_skill_out_of_the_library_and_back() {
        let mut w = world();
        let (cc, codex) = (w.targets[0].clone(), w.targets[1].clone());
        ops::install(&mut w.ctx(), "alpha", &cc).unwrap();
        ops::install(&mut w.ctx(), "alpha", &codex).unwrap();
        w.lib.set_meta("alpha", Some(vec!["git".into()]), Some(true)).unwrap();
        let created = w.lib.meta().skills["alpha"].created;
        let hash = fsutil::hash_dir(&w.lib.path("alpha")).unwrap();
        let targets = w.targets.clone();

        let a = archive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert_eq!(a.uninstalled, vec!["Claude Code".to_string(), "Codex".to_string()]);
        assert!(a.kept.is_empty() && a.errors.is_empty());
        // 라이브러리 목록에서 빠지고, 보관 폴더에 그대로 있어요.
        assert_eq!(w.lib.slugs(), vec!["beta".to_string()]);
        assert!(!w.lib.exists("alpha"));
        assert_eq!(fsutil::hash_dir(&w.lib.archive_root().join("alpha")).unwrap(), hash, "내용이 바뀌지 않아요");
        // 설치본은 지우지 않고 휴지통으로 옮겨요.
        assert!(!w.installed(".claude/skills/alpha") && !w.installed(".agents/skills/alpha"));
        assert!(w.in_trash("claude-code-alpha") && w.in_trash("codex-alpha"));
        assert!(w.man.get("claude-code", "alpha").is_none());
        let meta = w.lib.meta();
        assert!(!meta.skills.contains_key("alpha"));
        assert_eq!(meta.archived["alpha"].uninstalled, vec!["claude-code".to_string(), "codex".to_string()]);
        assert!(meta.archived["alpha"].at > 0);

        // 목록: 보관한 것만, 고정비와 함께.
        let l = list(&w.lib);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].slug.as_str(), l[0].name.as_str(), l[0].files), ("alpha", "alpha", 1));
        assert!(l[0].cost.tokens > context_cost::ENTRY_OVERHEAD_TOKENS && l[0].cost.estimated);
        // 스냅샷에도 안 나오고, 설치 위치에 "밖에 있는 스킬"로 남지도 않아요.
        let (snap, _) = build(&w.lib, &w.targets, &mut w.man, &w.env);
        assert_eq!(snap.counts.skills, 1);
        assert_eq!(snap.counts.external, 0);

        // 복원: 라이브러리·태그·즐겨찾기·설치본이 돌아와요.
        let r = unarchive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert_eq!(r.reinstalled, vec!["Claude Code".to_string(), "Codex".to_string()]);
        assert!(r.errors.is_empty());
        assert_eq!(fsutil::hash_dir(&w.lib.path("alpha")).unwrap(), hash);
        assert!(w.installed(".claude/skills/alpha") && w.installed(".agents/skills/alpha"));
        let meta = w.lib.meta();
        assert_eq!((meta.skills["alpha"].tags.clone(), meta.skills["alpha"].favorite, meta.skills["alpha"].created), (vec!["git".to_string()], true, created));
        assert!(meta.archived.is_empty());
        assert!(list(&w.lib).is_empty());
        assert!(!w.lib.archive_root().exists(), "빈 보관 폴더는 치워요");
        let r = w.targets[0].clone();
        assert_eq!(ops::current_status(&w.ctx(), "alpha", &r).unwrap(), Status::Synced);
    }

    #[test]
    fn modified_and_foreign_installs_are_left_alone() {
        let mut w = world();
        let cc = w.targets[0].clone();
        ops::install(&mut w.ctx(), "alpha", &cc).unwrap();
        // Claude Code에서 누가 고쳤어요.
        fs::write(w.env.home.join(".claude/skills/alpha/local.md"), "mine").unwrap();
        // Codex에는 이 앱이 설치하지 않은 같은 이름의 스킬이 있어요.
        w.t.write("home/.agents/skills/alpha/SKILL.md", "---\nname: alpha\ndescription: 남의 것\n---\n");
        let targets = w.targets.clone();

        let a = archive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert!(a.uninstalled.is_empty());
        assert_eq!(a.kept, vec!["Claude Code".to_string(), "Codex".to_string()]);
        assert!(w.installed(".claude/skills/alpha") && w.installed(".agents/skills/alpha"));
        assert!(w.env.home.join(".claude/skills/alpha/local.md").is_file());
        assert!(w.lib.meta().archived["alpha"].uninstalled.is_empty());

        // 복원해도 그 설치본들을 덮어쓰지 않아요.
        let r = unarchive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert!(r.reinstalled.is_empty() && r.errors.is_empty());
        assert_eq!(fs::read_to_string(w.env.home.join(".claude/skills/alpha/local.md")).unwrap(), "mine");
        assert!(fs::read_to_string(w.env.home.join(".agents/skills/alpha/SKILL.md")).unwrap().contains("남의 것"));
    }

    #[test]
    fn restore_never_overwrites_a_copy_that_appeared_meanwhile() {
        let mut w = world();
        let cc = w.targets[0].clone();
        ops::install(&mut w.ctx(), "alpha", &cc).unwrap();
        let targets = w.targets.clone();
        archive(&mut w.ctx(), "alpha", &targets).unwrap();
        w.t.write("home/.claude/skills/alpha/SKILL.md", "---\nname: alpha\ndescription: 그 사이 생긴 것\n---\n");
        let r = unarchive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert!(r.reinstalled.is_empty());
        assert!(fs::read_to_string(w.env.home.join(".claude/skills/alpha/SKILL.md")).unwrap().contains("그 사이 생긴 것"));
    }

    #[test]
    fn disabled_locations_are_not_touched_or_reinstalled() {
        let mut w = world();
        let cc = w.targets[0].clone();
        ops::install(&mut w.ctx(), "alpha", &cc).unwrap();
        let mut off = w.targets.clone();
        off[0].target.enabled = false;
        let a = archive(&mut w.ctx(), "alpha", &off).unwrap();
        assert!(a.uninstalled.is_empty() && a.kept.is_empty());
        assert!(w.installed(".claude/skills/alpha"), "꺼진 설치 위치는 그대로예요");

        // 보관할 때 치운 위치가 복원할 때 꺼져 있으면 다시 설치하지 않아요.
        let targets = w.targets.clone();
        unarchive(&mut w.ctx(), "alpha", &targets).unwrap();
        archive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert!(!w.installed(".claude/skills/alpha"));
        let r = unarchive(&mut w.ctx(), "alpha", &off).unwrap();
        assert!(r.reinstalled.is_empty());
        assert!(!w.installed(".claude/skills/alpha"));
    }

    #[test]
    fn conflicts_and_bad_names_are_refused() {
        let mut w = world();
        let targets = w.targets.clone();
        assert!(archive(&mut w.ctx(), "missing", &targets).is_err());
        assert!(archive(&mut w.ctx(), "../beta", &targets).is_err());
        assert!(archive(&mut w.ctx(), "_archive", &targets).is_err());
        assert!(unarchive(&mut w.ctx(), "alpha", &targets).is_err(), "보관한 적이 없어요");

        archive(&mut w.ctx(), "alpha", &targets).unwrap();
        // 같은 이름을 새로 만들면 복원을 막아요 (어느 쪽도 덮어쓰지 않아요).
        w.lib.create("alpha", "새로 만든 알파예요. 다른 내용이에요.").unwrap();
        let e = unarchive(&mut w.ctx(), "alpha", &targets).unwrap_err();
        assert!(e.contains("alpha"));
        assert!(w.lib.archive_root().join("alpha").is_dir());

        // 새 알파를 다시 보관하면 전에 보관한 것은 휴지통으로 밀려나요 (지워지지 않아요).
        archive(&mut w.ctx(), "alpha", &targets).unwrap();
        assert!(w.in_trash("archive-alpha-replaced"));
        assert!(fs::read_to_string(w.lib.archive_root().join("alpha/SKILL.md")).unwrap().contains("새로 만든 알파"));
    }

    #[test]
    fn archive_folder_never_shows_up_as_a_skill() {
        let mut w = world();
        let targets = w.targets.clone();
        archive(&mut w.ctx(), "alpha", &targets).unwrap();
        // 보관 폴더에 SKILL.md가 직접 있어도 스킬로 보지 않아요.
        w.t.write("lib/_archive/SKILL.md", "---\nname: x\ndescription: y\n---\n");
        assert_eq!(w.lib.slugs(), vec!["beta".to_string()]);
        assert!(w.lib.detail("_archive").is_err());
        assert!(w.lib.rename("beta", "_archive").is_err());
        // 손으로 옮겨 넣은 폴더도 목록에 나와요 (기록이 없으니 시각은 0).
        w.t.write("lib/_archive/manual/SKILL.md", "---\nname: manual\ndescription: 손으로 넣었어요\n---\n");
        w.t.write("lib/_archive/.hidden/SKILL.md", "x");
        let l = list(&w.lib);
        assert_eq!(l.iter().map(|a| a.slug.as_str()).collect::<Vec<_>>(), vec!["alpha", "manual"]);
        assert_eq!(l[1].at, 0);
        let r = unarchive(&mut w.ctx(), "manual", &targets).unwrap();
        assert!(r.errors.is_empty() && w.lib.exists("manual"));
    }
}
