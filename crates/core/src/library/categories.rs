//! 사용자 카테고리. 목록과 스킬↔카테고리 연결을 `.skills-library.json`에 같이 둬요.
//!
//! 연결은 스킬의 [`SkillMeta`](super::SkillMeta)에 있어서 이름 바꾸기·휴지통·보관·복원·복제를 그대로 따라가요.
//! 없어진 카테고리를 가리키는 연결은 저장할 때마다 지워요 (휴지통에 있던 스킬이 돌아올 때 등).

use super::{Library, LibraryMeta};
use crate::fsutil;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const NAME_MAX: usize = 24;
pub const MAX_CATEGORIES: usize = 60;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Category {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`. 비어 있으면 색 없음.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub order: u32,
}

impl LibraryMeta {
    pub(super) fn drop_dangling_categories(&mut self) {
        let ids: BTreeSet<&str> = self.categories.iter().map(|c| c.id.as_str()).collect();
        for m in self.skills.values_mut().chain(self.archived.values_mut().map(|a| &mut a.meta)) {
            if m.category.as_deref().is_some_and(|c| !ids.contains(c)) {
                m.category = None;
            }
        }
    }

    fn renumber(&mut self) {
        for (i, c) in self.categories.iter_mut().enumerate() {
            c.order = i as u32;
        }
    }
}

fn missing() -> String {
    tr!("그 카테고리가 없어요", "That category does not exist")
}

impl Library {
    pub fn categories(&self) -> Vec<Category> {
        let mut list = self.meta().categories;
        list.sort_by_key(|c| c.order);
        list
    }

    /// 카테고리를 만들거나(`id` 없음) 이름·색을 바꿔요. id를 돌려줘요.
    pub fn category_save(&self, id: Option<&str>, name: &str, color: Option<&str>) -> Result<String, String> {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME_MAX).collect();
        let name = name.trim_end().to_string();
        if name.is_empty() {
            return Err(tr!("카테고리 이름을 적어 주세요", "Enter a category name"));
        }
        let color = color.map(str::trim).filter(|c| !c.is_empty()).map(str::to_ascii_uppercase);
        if color.as_deref().is_some_and(|c| !crate::settings::is_hex_color(c)) {
            return Err(tr!("색은 #RRGGBB 모양이어야 해요", "Colors must look like #RRGGBB"));
        }
        let mut meta = self.meta();
        meta.categories.sort_by_key(|c| c.order);
        if meta.categories.iter().any(|c| Some(c.id.as_str()) != id && c.name.to_lowercase() == name.to_lowercase()) {
            return Err(tr!("'{name}' 카테고리가 이미 있어요", "A category named '{name}' already exists"));
        }
        let id = match id {
            Some(id) => {
                let c = meta.categories.iter_mut().find(|c| c.id == id).ok_or_else(missing)?;
                c.name = name;
                c.color = color;
                id.to_string()
            }
            None => {
                if meta.categories.len() >= MAX_CATEGORIES {
                    return Err(tr!("카테고리는 {MAX_CATEGORIES}개까지 만들 수 있어요", "You can create up to {MAX_CATEGORIES} categories"));
                }
                // 지운 카테고리의 id를 다시 쓰면 휴지통에서 돌아온 스킬이 엉뚱한 곳에 들어가요. 그래서 번호 대신 시각을 써요.
                let mut n = fsutil::now_ms();
                while meta.categories.iter().any(|c| c.id == format!("c{n}")) {
                    n += 1;
                }
                let id = format!("c{n}");
                meta.categories.push(Category { id: id.clone(), name, color, order: 0 });
                id
            }
        };
        meta.renumber();
        self.save_meta(&meta)?;
        Ok(id)
    }

    /// 카테고리만 지워요. 안에 있던 스킬은 미분류가 돼요.
    pub fn category_delete(&self, id: &str) -> Result<(), String> {
        let mut meta = self.meta();
        let before = meta.categories.len();
        meta.categories.retain(|c| c.id != id);
        if meta.categories.len() == before {
            return Err(missing());
        }
        meta.categories.sort_by_key(|c| c.order);
        meta.renumber();
        meta.drop_dangling_categories();
        self.save_meta(&meta)
    }

    /// `ids` 순서대로 늘어놓아요. 빠진 카테고리는 원래 순서로 뒤에 붙어요.
    pub fn category_reorder(&self, ids: &[String]) -> Result<(), String> {
        self.update_meta(|m| {
            m.categories.sort_by_key(|c| c.order);
            m.categories.sort_by_key(|c| ids.iter().position(|id| *id == c.id).unwrap_or(usize::MAX));
            m.renumber();
        })
    }

    /// 여러 스킬을 한 번에 옮겨요. `None`이면 미분류로. 라이브러리에 없는 이름은 건너뛰어요.
    pub fn set_category(&self, slugs: &[String], category: Option<&str>) -> Result<(), String> {
        if category.is_some_and(|id| !self.meta().categories.iter().any(|c| c.id == id)) {
            return Err(missing());
        }
        self.update_each(slugs, |m| m.category = category.map(Into::into))
    }

    /// 여러 스킬의 즐겨찾기를 한 번에 켜거나 꺼요.
    pub fn set_favorite(&self, slugs: &[String], favorite: bool) -> Result<(), String> {
        self.update_each(slugs, |m| m.favorite = favorite)
    }

    fn update_each(&self, slugs: &[String], f: impl Fn(&mut super::SkillMeta)) -> Result<(), String> {
        for s in slugs {
            Self::check_slug(s)?;
        }
        self.update_meta(|m| {
            for s in slugs.iter().filter(|s| self.exists(s)) {
                f(m.skills.entry(s.clone()).or_default());
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::testdir::TestDir;

    fn setup(name: &str) -> (TestDir, Library) {
        let t = TestDir::new(name);
        let lib = Library::new(t.path().join("lib"));
        for s in ["a", "b", "c"] {
            lib.create(s, "테스트용 스킬이에요. 테스트할 때 써요.").unwrap();
        }
        (t, lib)
    }

    fn of(lib: &Library, slug: &str) -> Option<String> {
        lib.list().into_iter().find(|s| s.slug == slug).unwrap().category
    }

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn create_rename_reorder_survive_a_restart() {
        let (_t, lib) = setup("cat-crud");
        let work = lib.category_save(None, "  작업   도구 ", Some("#5b8def")).unwrap();
        let docs = lib.category_save(None, "문서", None).unwrap();
        assert_ne!(work, docs);
        lib.set_category(&v(&["a", "b", "ghost"]), Some(&work)).unwrap();
        lib.category_reorder(&v(&[&docs, &work])).unwrap();
        lib.category_save(Some(&docs), "글쓰기", None).unwrap();

        // 앱을 다시 켠 것처럼 새로 읽어요.
        let again = Library::new(&lib.dir);
        let list = again.categories();
        assert_eq!(list.iter().map(|c| (c.name.as_str(), c.order)).collect::<Vec<_>>(), [("글쓰기", 0), ("작업 도구", 1)]);
        assert_eq!(list[1].color.as_deref(), Some("#5B8DEF"));
        assert_eq!((of(&again, "a"), of(&again, "c")), (Some(work.clone()), None));
        assert!(!again.meta().skills.contains_key("ghost"), "없는 스킬은 기록하지 않아요");

        // 이름만 바꿀 때 연결은 그대로예요.
        lib.set_category(&v(&["a"]), None).unwrap();
        assert_eq!((of(&lib, "a"), of(&lib, "b")), (None, Some(work)));
    }

    #[test]
    fn bad_input_is_rejected() {
        let (_t, lib) = setup("cat-bad");
        let id = lib.category_save(None, "Docs", None).unwrap();
        assert!(lib.category_save(None, "   ", None).is_err());
        assert!(lib.category_save(None, "docs", None).is_err(), "대소문자만 다른 이름은 같은 이름이에요");
        assert!(lib.category_save(None, "x", Some("red")).is_err());
        assert!(lib.category_save(Some("nope"), "x", None).is_err());
        assert!(lib.category_delete("nope").is_err());
        assert!(lib.set_category(&v(&["a"]), Some("nope")).is_err());
        assert!(lib.set_category(&v(&["../a"]), Some(&id)).is_err());
        assert!(lib.category_save(Some(&id), "DOCS", None).is_ok(), "자기 이름의 대소문자는 바꿀 수 있어요");
        let long = lib.category_save(None, &"가".repeat(80), None).unwrap();
        assert_eq!(lib.categories().iter().find(|c| c.id == long).unwrap().name.chars().count(), NAME_MAX);
    }

    #[test]
    fn mapping_follows_rename_duplicate_and_trash() {
        let (t, lib) = setup("cat-follow");
        let trash = t.path().join("trash");
        let id = lib.category_save(None, "Docs", None).unwrap();
        lib.set_category(&v(&["a", "b"]), Some(&id)).unwrap();
        lib.rename("a", "renamed").unwrap();
        assert_eq!(of(&lib, "renamed"), Some(id.clone()));
        assert!(!lib.meta().skills.contains_key("a"));
        let copy = lib.duplicate("renamed").unwrap();
        assert_eq!(of(&lib, &copy), Some(id.clone()));

        lib.delete("b", &trash).unwrap();
        assert!(!lib.meta().skills.contains_key("b"), "휴지통으로 가면 연결이 남지 않아요");
        lib.restore(&trash, &lib.trash_list(&trash).unwrap()[0].id).unwrap();
        assert_eq!(of(&lib, "b"), Some(id));
    }

    #[test]
    fn deleting_a_category_leaves_no_orphans_anywhere() {
        let (t, lib) = setup("cat-orphan");
        let trash = t.path().join("trash");
        let id = lib.category_save(None, "Docs", None).unwrap();
        lib.set_category(&v(&["a", "b", "c"]), Some(&id)).unwrap();
        lib.delete("b", &trash).unwrap();
        lib.update_meta(|m| {
            let meta = m.skills.remove("c").unwrap();
            m.archived.insert("c".into(), crate::library::ArchivedMeta { meta, ..Default::default() });
        })
        .unwrap();

        lib.category_delete(&id).unwrap();
        assert!(lib.exists("a"), "스킬은 지우지 않아요");
        assert_eq!(of(&lib, "a"), None);
        assert_eq!(lib.meta().archived["c"].meta.category, None);
        // 휴지통에 있던 스킬은 돌아올 때 미분류가 돼요. 새 카테고리를 만들어도 섞이지 않아요.
        assert_ne!(lib.category_save(None, "New", None).unwrap(), id);
        lib.restore(&trash, &lib.trash_list(&trash).unwrap()[0].id).unwrap();
        assert_eq!(lib.meta().skills["b"].category, None);
    }

    #[test]
    fn old_files_load_and_bulk_favorite_keeps_the_rest() {
        let (_t, lib) = setup("cat-old");
        std::fs::write(lib.dir.join(crate::library::META_FILE), r#"{"v":1,"skills":{"a":{"tags":["x"],"favorite":false,"created":5},"b":{"category":"gone"}}}"#).unwrap();
        assert!(lib.categories().is_empty());
        assert_eq!(of(&lib, "b"), None, "없는 카테고리는 미분류로 보여요");
        lib.set_favorite(&v(&["a", "b"]), true).unwrap();
        let m = lib.meta().skills;
        assert_eq!((m["a"].favorite, m["a"].tags.len(), m["a"].created, m["b"].favorite), (true, 1, 5, true));
        assert_eq!(m["b"].category, None);
    }
}
