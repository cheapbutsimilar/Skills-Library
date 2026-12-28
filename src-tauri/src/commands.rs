//! JS → Rust 명령.
//!
//! 창을 만들거나 닫거나, 대화상자를 여는 명령은 Windows WebView2 교착을 피하려고 모두 `async`예요 (HANDOFF §5.1).
//! 무언가 바꾸는 명령은 끝나면 새 스냅샷을 모든 창에 뿌리고, 호출한 쪽에도 돌려줘요.

use skillslib_core::tr;
use crate::state::AppState;
use crate::updater::{self, UpdateInfo};
use crate::security::{self, BackupItem, PendingView, ReportView};
use crate::{apply, github, hotkeys, menu, windows};
use serde::Serialize;
use serde_json::Value;
use skillslib_core::library::{SkillDetail, TrashEntry};
use skillslib_core::cleanup;
use skillslib_core::health::{self, archive, transcripts, HealthReport};
use skillslib_core::library::Library;
use skillslib_core::ops;
use skillslib_core::settings::{self, Settings};
use skillslib_core::skill;
use skillslib_core::snapshot::{Resolved, Snapshot};
use skillslib_core::targets::{Agent, CLAUDE_APP};
use skillslib_core::validate::{self, Issue};
use skillslib_core::{backup, diff, fsutil, i18n, zipio};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

pub fn emit_snapshot(app: &AppHandle) -> Snapshot {
    let st = app.state::<AppState>();
    let snap = st.refresh();
    crate::tray_icon::update(app, &snap.counts);
    let _ = app.emit("snapshot", &snap);
    // 새로 생겼거나 내용이 바뀐 스킬은 백그라운드에서 보안 검사하고, 끝나면 스냅샷을 다시 보내요.
    security::kick(app);
    snap
}

pub fn toast(app: &AppHandle, msg: &str) {
    let _ = app.emit("event", serde_json::json!({ "type": "toast", "msg": msg }));
}

fn find_target(targets: &[Resolved], id: &str) -> Res<Resolved> {
    targets.iter().find(|r| r.target.id == id).cloned().ok_or_else(|| tr!("그 설치 위치를 찾지 못했어요", "Could not find that install location"))
}

/// 자동 동기화가 켜져 있으면, 따로 고치지 않은 설치본을 업데이트해요.
fn auto_sync(st: &AppState, slugs: &[String]) -> (Vec<String>, Vec<String>) {
    if !st.settings().auto_sync {
        return (vec![], vec![]);
    }
    // 방금 고친 내용이 BLOCK 판정이면 설치본으로 퍼뜨리지 않아요.
    let blocked = st.security.blocked_among(&st.library(), slugs);
    let allowed: Vec<String> = slugs.iter().filter(|s| !blocked.contains(s)).cloned().collect();
    let (done, mut errs) = st.with_ops(|ctx, targets, _| {
        let (done, errs) = ops::push_updates(ctx, &allowed, targets);
        (done.into_iter().map(|(_, t)| t).collect::<Vec<String>>(), errs)
    });
    errs.extend(blocked.iter().map(|s| security::blocked_message(s)));
    (done, errs)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitData {
    settings: Settings,
    snapshot: Snapshot,
    version: String,
    platform: &'static str,
    release: bool,
    update: Option<UpdateInfo>,
    data_dir: String,
    default_library: String,
    hotkey_error: Option<String>,
    first_run: bool,
    first_imported: usize,
}

#[tauri::command]
pub async fn init(app: AppHandle, st: State<'_, AppState>) -> Res<InitData> {
    let snapshot = st.lock().snapshot.clone().unwrap_or_else(|| st.refresh());
    Ok(InitData {
        settings: st.settings(),
        snapshot,
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        release: updater::RELEASE,
        update: st.update.lock().unwrap().clone(),
        data_dir: st.paths.data.to_string_lossy().into(),
        default_library: st.paths.default_library.to_string_lossy().into(),
        hotkey_error: st.hotkey_error.lock().unwrap().clone(),
        first_run: st.first_run,
        first_imported: st.first_imported.load(std::sync::atomic::Ordering::SeqCst),
    })
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, st: State<'_, AppState>, patch: Value) -> Res<Settings> {
    let (old, new) = {
        let mut g = st.lock();
        let old = g.settings.clone();
        g.settings = settings::apply_patch(&old, &patch);
        (old, g.settings.clone())
    };
    st.save_settings()?;
    apply::apply(&app, &old, &new);
    Ok(new)
}

#[tauri::command]
pub async fn refresh(app: AppHandle) -> Res<Snapshot> {
    Ok(emit_snapshot(&app))
}

#[tauri::command]
pub async fn skill_get(st: State<'_, AppState>, slug: String) -> Res<SkillDetail> {
    st.library().detail(&slug)
}

/// 편집 중인 내용을 저장하지 않고 검사해요.
#[tauri::command]
pub async fn skill_check(slug: String, raw: String) -> Res<Vec<Issue>> {
    Ok(validate::check(&skill::parse(&raw), &slug, true))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    slug: String,
    synced: Vec<String>,
    errors: Vec<String>,
    snapshot: Snapshot,
}

fn finish_save(app: &AppHandle, st: &AppState, slug: String, renamed_from: Option<String>) -> SaveResult {
    let mut errors = Vec::new();
    if let Some(old) = renamed_from {
        st.security.rename(&old, &slug);
        // 이름과 함께 바뀐 내용이 BLOCK 판정이면 새 이름으로 설치하지 않아요 (설치 게이트).
        let blocked = !st.security.blocked_among(&st.library(), std::slice::from_ref(&slug)).is_empty();
        errors.extend(st.with_ops(|ctx, targets, _| ops::follow_rename(ctx, &old, &slug, targets, blocked)));
    }
    let (synced, errs) = auto_sync(st, std::slice::from_ref(&slug));
    errors.extend(errs);
    SaveResult { slug, synced, errors, snapshot: emit_snapshot(app) }
}

#[tauri::command]
pub async fn skill_save(app: AppHandle, st: State<'_, AppState>, slug: String, raw: String) -> Res<SaveResult> {
    let (new, old) = st.library().save_raw(&slug, &raw)?;
    Ok(finish_save(&app, &st, new, old))
}

#[tauri::command]
pub async fn skill_save_fields(
    app: AppHandle,
    st: State<'_, AppState>,
    slug: String,
    name: String,
    description: String,
    body: String,
) -> Res<SaveResult> {
    let lib = st.library();
    let cur = lib.detail(&slug)?;
    let raw = skill::with_fields(&cur.raw, &name, &description, Some(&body))?;
    let (new, old) = lib.save_raw(&slug, &raw)?;
    Ok(finish_save(&app, &st, new, old))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlugResult {
    slug: String,
    snapshot: Snapshot,
}

#[tauri::command]
pub async fn skill_create(app: AppHandle, st: State<'_, AppState>, name: String, description: String) -> Res<SlugResult> {
    let slug = st.library().create(&name, &description)?;
    Ok(SlugResult { slug, snapshot: emit_snapshot(&app) })
}

#[tauri::command]
pub async fn skill_duplicate(app: AppHandle, st: State<'_, AppState>, slug: String) -> Res<SlugResult> {
    let slug = st.library().duplicate(&slug)?;
    Ok(SlugResult { slug, snapshot: emit_snapshot(&app) })
}

/// 라이브러리에서 지워요. `uninstall`이면 이 앱이 설치했고 따로 고치지 않은 설치본도 같이 휴지통으로 옮겨요.
#[tauri::command]
pub async fn skill_delete(app: AppHandle, st: State<'_, AppState>, slug: String, uninstall: bool) -> Res<Snapshot> {
    let result = st.with_ops(|ctx, targets, _| ops::trash_skill(ctx, &slug, targets, uninstall));
    let snapshot = emit_snapshot(&app);
    result.map(|_| snapshot)
}

#[tauri::command]
pub async fn trash_list(st: State<'_, AppState>) -> Res<Vec<TrashEntry>> {
    st.library().trash_list(&st.paths.trash)
}

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum TrashAction {
    Move,
    Restore,
    Purge,
}

#[derive(Serialize)]
pub struct TrashResult {
    snapshot: Snapshot,
    errors: Vec<String>,
}

/// Emptying uses the exact IDs shown at confirmation, excluding any later arrivals.
#[tauri::command]
pub async fn trash_apply(
    app: AppHandle, st: State<'_, AppState>, action: TrashAction, ids: Vec<String>, uninstall: bool,
) -> Res<TrashResult> {
    let errors = st.with_ops(|ctx, targets, _| {
        let mut errors = Vec::new();
        for id in ids {
            let result = match action {
                TrashAction::Move => ops::trash_skill(ctx, &id, targets, uninstall),
                TrashAction::Restore => ctx.lib.restore(ctx.trash, &id),
                TrashAction::Purge => ctx.lib.purge(ctx.trash, &id),
            };
            if let Err(e) = result {
                errors.push(format!("{id}: {e}"));
            }
        }
        errors
    });
    Ok(TrashResult { snapshot: emit_snapshot(&app), errors })
}

/// 스킬 건강 리포트를 만들어요: 컨텍스트 고정비(추정) + 로컬 에이전트 로그에서 읽은 발동 횟수.
/// 로그는 읽기만 하고, 어디로도 보내지 않아요.
fn health_build(st: &AppState) -> HealthReport {
    let s = st.settings();
    let cfg = health::Config::from(&s.health);
    let now = fsutil::now_ms();
    // 로그 읽기는 오래 걸릴 수 있어서 상태 잠금 밖에서 해요.
    let usage = {
        let mut cache = st.health_cache.lock().unwrap_or_else(|e| e.into_inner());
        transcripts::scan(&transcripts::adapters(), &st.log_env, now, health::lookback_days(&cfg), &mut cache)
    };
    let cached = st.lock().snapshot.clone();
    let snap = cached.unwrap_or_else(|| st.refresh());
    let archived = archive::list(&Library::new(st.library_dir(&s)));
    let g = st.lock();
    health::build(&snap, &g.manifest, &usage, archived, &cfg, &st.env, now)
}

#[tauri::command]
pub async fn health_report(st: State<'_, AppState>) -> Res<HealthReport> {
    Ok(health_build(&st))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveResult {
    pub archived: Vec<archive::Archived>,
    pub errors: Vec<String>,
    pub snapshot: Snapshot,
    pub health: HealthReport,
}

/// 스킬을 보관해요 (지우지 않고 라이브러리의 `_archive/`로 옮겨요). 설치본은 이 앱이 설치했고 바뀌지 않은 것만 휴지통으로 옮겨요.
#[tauri::command]
pub async fn skill_archive(app: AppHandle, st: State<'_, AppState>, slugs: Vec<String>) -> Res<ArchiveResult> {
    let (archived, errors) = st.with_ops(|ctx, targets, _| {
        let (mut done, mut errs) = (Vec::new(), Vec::new());
        for slug in &slugs {
            match archive::archive(ctx, slug, targets) {
                Ok(a) => {
                    errs.extend(a.errors.iter().cloned());
                    done.push(a);
                }
                Err(e) => errs.push(e),
            }
        }
        (done, errs)
    });
    let snapshot = emit_snapshot(&app);
    if archived.is_empty() {
        if let Some(e) = errors.first() {
            return Err(e.clone());
        }
    }
    Ok(ArchiveResult { archived, errors, snapshot, health: health_build(&st) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnarchiveResult {
    pub restored: archive::Restored,
    pub snapshot: Snapshot,
    pub health: HealthReport,
}

/// 보관한 스킬을 라이브러리로 되돌리고, 보관할 때 치운 설치 위치 중 비어 있는 곳에 다시 설치해요.
#[tauri::command]
pub async fn skill_unarchive(app: AppHandle, st: State<'_, AppState>, slug: String) -> Res<UnarchiveResult> {
    let restored = st.with_ops(|ctx, targets, _| archive::unarchive(ctx, &slug, targets));
    let snapshot = emit_snapshot(&app);
    Ok(UnarchiveResult { restored: restored?, snapshot, health: health_build(&st) })
}

#[tauri::command]
pub async fn skill_meta(
    app: AppHandle,
    st: State<'_, AppState>,
    slug: String,
    tags: Option<Vec<String>>,
    favorite: Option<bool>,
) -> Res<Snapshot> {
    st.with_ops(|ctx, _, _| ctx.lib.set_meta(&slug, tags, favorite))?;
    Ok(emit_snapshot(&app))
}

/// 여러 스킬의 즐겨찾기를 한 번에 켜거나 꺼요.
#[tauri::command]
pub async fn skills_favorite(app: AppHandle, st: State<'_, AppState>, slugs: Vec<String>, favorite: bool) -> Res<Snapshot> {
    st.with_ops(|ctx, _, _| ctx.lib.set_favorite(&slugs, favorite))?;
    Ok(emit_snapshot(&app))
}

/// 여러 스킬을 한 카테고리로 옮겨요. `category`가 없으면 미분류로.
#[tauri::command]
pub async fn skills_category(app: AppHandle, st: State<'_, AppState>, slugs: Vec<String>, category: Option<String>) -> Res<Snapshot> {
    st.with_ops(|ctx, _, _| ctx.lib.set_category(&slugs, category.as_deref()))?;
    Ok(emit_snapshot(&app))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySaved {
    pub id: String,
    pub snapshot: Snapshot,
}

/// 카테고리를 만들거나(`id` 없음) 이름·색을 바꿔요.
#[tauri::command]
pub async fn category_save(app: AppHandle, st: State<'_, AppState>, id: Option<String>, name: String, color: Option<String>) -> Res<CategorySaved> {
    let id = st.with_ops(|ctx, _, _| ctx.lib.category_save(id.as_deref(), &name, color.as_deref()))?;
    Ok(CategorySaved { id, snapshot: emit_snapshot(&app) })
}

/// 카테고리만 지워요. 안에 있던 스킬은 미분류가 돼요.
#[tauri::command]
pub async fn category_delete(app: AppHandle, st: State<'_, AppState>, id: String) -> Res<Snapshot> {
    st.with_ops(|ctx, _, _| ctx.lib.category_delete(&id))?;
    Ok(emit_snapshot(&app))
}

#[tauri::command]
pub async fn category_reorder(app: AppHandle, st: State<'_, AppState>, ids: Vec<String>) -> Res<Snapshot> {
    st.with_ops(|ctx, _, _| ctx.lib.category_reorder(&ids))?;
    Ok(emit_snapshot(&app))
}

#[tauri::command]
pub async fn file_read(st: State<'_, AppState>, slug: String, path: String) -> Res<String> {
    st.library().read_file(&slug, &path)
}

#[tauri::command]
pub async fn file_write(app: AppHandle, st: State<'_, AppState>, slug: String, path: String, content: String) -> Res<SaveResult> {
    st.library().write_file(&slug, &path, &content)?;
    Ok(finish_save(&app, &st, slug, None))
}

#[tauri::command]
pub async fn file_delete(app: AppHandle, st: State<'_, AppState>, slug: String, path: String) -> Res<SaveResult> {
    let trash = st.paths.trash.clone();
    st.library().delete_file(&slug, &path, &trash)?;
    Ok(finish_save(&app, &st, slug, None))
}

/// 스킬을 설치 위치 하나에 설치·업데이트해요. 마지막 보안 검사 결과가 BLOCK이면 막아요 —
/// 화면에서 경고를 보고 "그래도 설치"를 고른 경우(`force`)에만 진행해요.
#[tauri::command]
pub async fn install(
    app: AppHandle,
    st: State<'_, AppState>,
    slug: String,
    target: String,
    force: Option<bool>,
) -> Res<Snapshot> {
    if let Err(e) = st.security.guard_install(&st.library(), &slug, force.unwrap_or(false)) {
        emit_snapshot(&app);
        return Err(e);
    }
    st.with_ops(|ctx, targets, _| ops::install(ctx, &slug, &find_target(targets, &target)?))?;
    Ok(emit_snapshot(&app))
}

#[tauri::command]
pub async fn uninstall(app: AppHandle, st: State<'_, AppState>, slug: String, target: String) -> Res<Snapshot> {
    st.with_ops(|ctx, targets, _| ops::uninstall(ctx, &slug, &find_target(targets, &target)?))?;
    Ok(emit_snapshot(&app))
}

/// 설치 위치에서 고친 내용을 라이브러리로 가져와요. 자동 동기화가 켜져 있으면 다른 곳에도 퍼져요.
#[tauri::command]
pub async fn pull(app: AppHandle, st: State<'_, AppState>, slug: String, target: String) -> Res<SaveResult> {
    st.with_ops(|ctx, targets, _| ops::pull(ctx, &slug, &find_target(targets, &target)?))?;
    Ok(finish_save(&app, &st, slug, None))
}

#[tauri::command]
pub async fn import_target(app: AppHandle, st: State<'_, AppState>, target: String, dir: String) -> Res<SlugResult> {
    let slug = st.with_ops(|ctx, targets, _| ops::import_from_target(ctx, &dir, &find_target(targets, &target)?))?;
    Ok(SlugResult { slug, snapshot: emit_snapshot(&app) })
}

/// 설치 위치에만 있는 스킬을 전부 라이브러리로 가져와요.
#[tauri::command]
pub async fn import_all_external(app: AppHandle) -> Res<ImportResult> {
    Ok(import_all_external_inner(&app))
}

pub fn import_all_external_inner(app: &AppHandle) -> ImportResult {
    let st = app.state::<AppState>();
    let (slugs, errors) = st.with_ops(|ctx, targets, _| ops::import_all_external(ctx, targets));
    ImportResult { slugs, errors, pending: vec![], snapshot: emit_snapshot(app) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub done: usize,
    pub errors: Vec<String>,
    snapshot: Snapshot,
}

#[tauri::command]
pub async fn sync_all(app: AppHandle, st: State<'_, AppState>) -> Res<SyncResult> {
    Ok(sync_all_inner(&app, &st))
}

pub fn sync_all_inner(app: &AppHandle, st: &AppState) -> SyncResult {
    let lib = st.library();
    // BLOCK 판정을 받은 스킬은 업데이트를 퍼뜨리지 않고 알려 줘요.
    let blocked = st.security.blocked_among(&lib, &lib.slugs());
    let (done, mut errors, held) = st.with_ops(|ctx, targets, _| {
        let slugs: Vec<String> = ctx.lib.slugs().into_iter().filter(|s| !blocked.contains(s)).collect();
        let (done, errors) = ops::push_updates(ctx, &slugs, targets);
        let held: Vec<String> = blocked
            .iter()
            .filter(|s| {
                targets.iter().filter(|r| r.target.enabled).any(|r| {
                    matches!(ops::current_status(ctx, s, r), Ok(skillslib_core::sync::Status::LibraryNewer))
                })
            })
            .cloned()
            .collect();
        (done, errors, held)
    });
    errors.extend(held.iter().map(|s| security::blocked_message(s)));
    SyncResult { done: done.len(), errors, snapshot: emit_snapshot(app) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub slugs: Vec<String>,
    pub errors: Vec<String>,
    /// 보안 검사에서 CAUTION · BLOCK을 받아 사용자 확인을 기다리는 스킬 (아직 가져오지 않았어요)
    pub pending: Vec<PendingView>,
    snapshot: Snapshot,
}

/// GitHub 저장소·하위 폴더 URL에서 스킬을 받아 검사하고 라이브러리에 넣어요.
/// 오류가 있는 스킬은 건너뛰고 이유를 `errors`에 담아요.
#[tauri::command]
pub async fn import_github(app: AppHandle, url: String) -> Res<ImportResult> {
    let st = app.state::<AppState>();
    let tmp = st.paths.tmp.clone();
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let f = github::fetch(&url, &tmp).await?;
    let cleanup = || {
        if let Some(d) = f.root.parent() {
            let _ = std::fs::remove_dir_all(d);
        }
    };
    let (roots, skipped) = skillslib_core::github::validated_roots(&f.root);
    if roots.is_empty() {
        cleanup();
        return Err(match skipped.first() {
            Some(e) => tr!("가져올 수 있는 스킬이 없어요 — {e}", "No importable skills — {e}"),
            None => {
                let l = &f.label;
                tr!("{l}에서 SKILL.md가 있는 폴더를 찾지 못했어요", "No folder with a SKILL.md was found in {l}")
            }
        });
    }
    // 저장소 평판(만든 날·별·커밋 수…)도 같이 봐요. 못 받아 오면 그 엔진만 건너뛰어요.
    let meta = github::fetch_meta(&url).await;
    let mut g = st.security.import_roots(&tmp, &st.library(), &roots, &f.label, meta.as_ref());
    g.errors.extend(skipped);
    cleanup();
    Ok(ImportResult { slugs: g.slugs, errors: g.errors, pending: g.pending, snapshot: emit_snapshot(&app) })
}

/// 보안 검사에서 CAUTION · BLOCK을 받아 붙잡아 둔 스킬을, 사용자가 결과를 보고 확인했을 때 가져와요.
/// BLOCK은 위험을 확인했다는 체크(`acknowledged`)가 있어야 해요.
#[tauri::command]
pub async fn import_confirm(app: AppHandle, st: State<'_, AppState>, id: String, acknowledged: Option<bool>) -> Res<ImportResult> {
    let slug = st.security.confirm(&st.library(), &id, acknowledged.unwrap_or(false))?;
    Ok(ImportResult { slugs: vec![slug], errors: vec![], pending: vec![], snapshot: emit_snapshot(&app) })
}

/// 붙잡아 둔 스킬을 가져오지 않고 버려요.
#[tauri::command]
pub async fn import_discard(st: State<'_, AppState>, ids: Vec<String>) -> Res<()> {
    st.security.discard(&ids);
    Ok(())
}

/// 스킬 · 폴더 · 파일 하나를 정적으로 검사해요 (읽기만 하고 실행하지 않아요).
/// `target_or_path`가 라이브러리 스킬 이름이면 그 스킬을 다시 검사해서 결과를 기억하고,
/// 폴더·파일 경로면 그 자리에서 검사만 해요. GitHub 주소면 임시로 받아서 검사하고 지워요.
/// `{ verdict: "SAFE" | "CAUTION" | "BLOCK", score: 0..100, findings: [...] }`를 돌려줘요.
#[tauri::command]
pub async fn scan_skill_security(app: AppHandle, target_or_path: String) -> Res<ReportView> {
    let st = app.state::<AppState>();
    let input = target_or_path.trim().to_string();
    if input.is_empty() {
        return Err(tr!("검사할 스킬 이름이나 경로를 알려 주세요", "Give a skill name or a path to scan"));
    }
    let lib = st.library();
    if !input.contains(['/', '\\']) && lib.exists(&input) {
        let record = st.security.ensure(&lib, &input, true)?;
        emit_snapshot(&app);
        return Ok(ReportView::new(&record, &input, Some(&input)));
    }
    let scan_error = |e: std::io::Error| tr!("보안 검사를 하지 못했어요 — {e}", "Could not run the security scan — {e}");
    let record = |report| skillslib_core::security::store::Record::new(String::new(), report, fsutil::now_ms());
    if input.starts_with("https://") || input.starts_with("http://") || input.starts_with("github.com/") {
        let tmp = st.paths.tmp.clone();
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let f = github::fetch(&input, &tmp).await?;
        let meta = github::fetch_meta(&input).await;
        let report = skillslib_core::security::scan_skill_dir(&f.root, meta.as_ref());
        if let Some(d) = f.root.parent() {
            let _ = std::fs::remove_dir_all(d);
        }
        return Ok(ReportView::new(&record(report.map_err(scan_error)?), &f.label, None));
    }
    let path = PathBuf::from(&input);
    let report = if path.is_dir() {
        skillslib_core::security::scan_skill_dir(&path, None)
    } else if path.is_file() && is_markdown(&path) && !path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("SKILL.md")) {
        // .md 하나는 가져올 때 SKILL.md가 돼요. 같은 기준(에이전트 지침 파일)으로 검사해요.
        skillslib_core::security::load_single_file(&path, Some("SKILL.md")).map(|loaded| {
            let input = skillslib_core::security::AnalysisInput::files(&loaded.files);
            skillslib_core::security::evaluate(&input, loaded.notes)
        })
    } else if path.is_file() {
        skillslib_core::security::scan_path(&path, None)
    } else {
        return Err(tr!(
            "{input}: 라이브러리 스킬도, 있는 폴더·파일도 아니에요",
            "{input}: not a library skill, nor an existing folder or file"
        ));
    };
    Ok(ReportView::new(&record(report.map_err(scan_error)?), &input, None))
}

/// 라이브러리 스킬의 마지막 검사 결과를 돌려줘요 (없거나 내용이 바뀌었으면 지금 검사해요).
#[tauri::command]
pub async fn security_report(app: AppHandle, st: State<'_, AppState>, slug: String) -> Res<ReportView> {
    let known = st.lock().snapshot.as_ref().is_some_and(|s| s.skills.iter().any(|v| v.skill.slug == slug && v.security.is_some()));
    let record = st.security.ensure(&st.library(), &slug, false)?;
    if !known {
        emit_snapshot(&app);
    }
    Ok(ReportView::new(&record, &slug, Some(&slug)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareResult {
    code: String,
    url: String,
    expires_in_days: u32,
    bytes: u64,
    count: usize,
}

/// 고른 스킬(목록이 비어 있으면 라이브러리 전체)을 ZIP 하나로 묶어 공유 코드·링크를 만들어요.
/// 코드는 30일 뒤에 자동으로 만료돼요.
#[tauri::command]
pub async fn share_upload(st: State<'_, AppState>, slugs: Vec<String>) -> Res<ShareResult> {
    let lib = st.library();
    let picked = if slugs.is_empty() { lib.slugs() } else { slugs };
    if picked.is_empty() {
        return Err(tr!(
            "공유할 스킬이 없어요 — 먼저 라이브러리에 스킬을 넣어 주세요",
            "There is nothing to share — add skills to the library first"
        ));
    }
    let mut pairs = Vec::with_capacity(picked.len());
    for slug in picked {
        if !fsutil::safe_rel(&slug) || slug.contains(['/', '\\']) {
            return Err(tr!("스킬 이름이 올바르지 않아요", "The skill name is not valid"));
        }
        if !lib.exists(&slug) {
            return Err(tr!("라이브러리에 {slug}가 없어요", "There is no {slug} in the library"));
        }
        pairs.push((slug.clone(), lib.path(&slug)));
    }
    std::fs::create_dir_all(&st.paths.tmp).map_err(|e| e.to_string())?;
    let zip = st.paths.tmp.join(format!("share-{}.zip", fsutil::now_ms()));
    let bundle = skillslib_core::share::pack(&pairs, &zip)?;
    let data = std::fs::read(&zip).map_err(|e| tr!("ZIP을 읽지 못했어요 — {e}", "Could not read the ZIP — {e}"))?;
    let _ = std::fs::remove_file(&zip);
    let p = crate::share::upload(data).await?;
    Ok(ShareResult { code: p.code, url: p.url, expires_in_days: p.expires_in_days, bytes: bundle.bytes, count: bundle.count })
}

/// 공유 코드·링크로 받은 묶음을 풀어 라이브러리에 넣어요 (ZIP 가져오기와 같은 검사·중복 확인).
#[tauri::command]
pub async fn import_share(app: AppHandle, input: String) -> Res<ImportResult> {
    let code = skillslib_core::share::parse_code(&input)?;
    let data = crate::share::download(&code).await?;
    let st = app.state::<AppState>();
    let dir = st.paths.tmp.join(format!("share-{}", fsutil::now_ms()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let zip = dir.join(format!("skills-{code}.zip"));
    std::fs::write(&zip, &data).map_err(|e| tr!("받은 파일을 저장하지 못했어요 — {e}", "Could not save the download — {e}"))?;
    let r = import_paths_inner(&app, &[zip]);
    let _ = std::fs::remove_dir_all(&dir);
    if r.slugs.is_empty() && r.errors.is_empty() && r.pending.is_empty() {
        return Err(tr!(
            "{code} 묶음에서 가져올 스킬을 찾지 못했어요",
            "No importable skill was found in bundle {code}"
        ));
    }
    Ok(r)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffResult {
    slug: String,
    target: String,
    target_name: String,
    library_path: String,
    installed_path: String,
    diff: diff::DirDiff,
}

/// 라이브러리 원본과 설치본의 차이를 보여줘요 (덮어쓰기·가져오기 전에).
#[tauri::command]
pub async fn diff(st: State<'_, AppState>, slug: String, target: String) -> Res<DiffResult> {
    if slug.is_empty() || !fsutil::safe_rel(&slug) || slug.contains(['/', '\\']) {
        return Err(tr!("스킬 이름이 올바르지 않아요", "The skill name is not valid"));
    }
    let resolved = st.resolved(&st.settings());
    let r = find_target(&resolved, &target)?;
    let lib = st.library();
    if !lib.exists(&slug) {
        return Err(tr!("라이브러리에 그 스킬이 없어요", "That skill is not in the library"));
    }
    let inst = r.dir.join(&slug);
    if !inst.is_dir() {
        return Err(tr!("설치 위치에 그 스킬이 없어요", "That skill is not in this location"));
    }
    let lp = lib.path(&slug);
    Ok(DiffResult {
        diff: diff::compare(&lp, &inst),
        library_path: lp.to_string_lossy().into(),
        installed_path: inst.to_string_lossy().into(),
        target_name: r.target.name.clone(),
        target,
        slug,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallAllResult {
    done: Vec<String>,
    errors: Vec<String>,
    snapshot: Snapshot,
}

/// 켜진 설치 위치 전부에 한 번에 설치·업데이트해요. 따로 고친 설치본은 그대로 둬요.
/// 마지막 보안 검사 결과가 BLOCK이면 막아요 (`force`는 경고를 보고 진행한 경우).
#[tauri::command]
pub async fn install_all(app: AppHandle, st: State<'_, AppState>, slug: String, force: Option<bool>) -> Res<InstallAllResult> {
    if let Err(e) = st.security.guard_install(&st.library(), &slug, force.unwrap_or(false)) {
        emit_snapshot(&app);
        return Err(e);
    }
    let (done, errors) = st.with_ops(|ctx, targets, _| ops::install_everywhere(ctx, &slug, targets));
    Ok(InstallAllResult { done, errors, snapshot: emit_snapshot(&app) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryInstallResult {
    target: String,
    target_name: String,
    /// 이번에 새로 설치하거나 업데이트한 스킬
    installed: Vec<String>,
    /// 이미 라이브러리와 같아서 건너뛴 스킬 수
    up_to_date: usize,
    /// 설치 위치에서 따로 바뀌어서 그대로 둔 스킬
    skipped: Vec<String>,
    /// 보안 검사에서 BLOCK 판정을 받아 설치하지 않은 스킬
    blocked: Vec<String>,
    errors: Vec<String>,
    snapshot: Snapshot,
}

/// 설치 위치(에이전트 폴더) 하나에 라이브러리의 스킬을 전부 설치·업데이트해요.
/// 이미 최신인 스킬은 건너뛰고, 설치 위치에서 따로 고친 스킬은 그대로 둬요.
/// 보안 검사에서 BLOCK 판정을 받은 스킬은 설치하지 않고 `blocked`로 알려 줘요.
#[tauri::command]
pub async fn install_library(app: AppHandle, st: State<'_, AppState>, target: String) -> Res<LibraryInstallResult> {
    let lib = st.library();
    let blocked = st.security.blocked_among(&lib, &lib.slugs());
    let (target_name, r) = st.with_ops(|ctx, targets, _| {
        let found = find_target(targets, &target)?;
        if !found.target.enabled {
            return Err(tr!(
                "꺼진 설치 위치예요 — 설치 위치에서 먼저 켜 주세요",
                "This location is off — turn it on first"
            ));
        }
        Ok((found.target.name.clone(), ops::install_library(ctx, &found, &blocked)))
    })?;
    Ok(LibraryInstallResult {
        target,
        target_name,
        installed: r.installed,
        up_to_date: r.up_to_date,
        skipped: r.skipped,
        blocked: r.blocked,
        errors: r.errors,
        snapshot: emit_snapshot(&app),
    })
}

/// 화면 언어가 정해지거나 바뀌면 불러요. 앱 메시지·트레이 메뉴도 그 언어로 바꿔요.
#[tauri::command]
pub async fn set_lang(app: AppHandle, lang: String) -> Res<Snapshot> {
    i18n::set_lang(&lang);
    menu::relabel(&app);
    Ok(emit_snapshot(&app))
}

fn is_markdown(p: &Path) -> bool {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| e == "md" || e == "markdown")
}

/// .md 파일 하나를 `tmp/<이름>/SKILL.md`로 옮겨 적어 스킬 폴더로 만들어요.
fn markdown_root(p: &Path, tmp: &Path) -> Result<PathBuf, String> {
    let raw = std::fs::read(p).map_err(|e| tr!("파일을 읽지 못했어요 — {e}", "Could not read the file — {e}"))?;
    let raw = String::from_utf8(raw).map_err(|_| tr!("UTF-8 텍스트 파일이 아니에요", "Not a UTF-8 text file"))?;
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (name, md) = skill::from_markdown(&raw, &stem);
    let dir = tmp.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| tr!("폴더를 만들지 못했어요 — {e}", "Could not create the folder — {e}"))?;
    std::fs::write(dir.join(skill::SKILL_FILE), md).map_err(|e| tr!("SKILL.md를 쓰지 못했어요 — {e}", "Could not write SKILL.md — {e}"))?;
    Ok(dir)
}

/// 폴더·ZIP·.md 파일 경로들을 라이브러리로 가져와요 (대화상자·끌어다 놓기 공통).
pub fn import_paths_inner(app: &AppHandle, paths: &[PathBuf]) -> ImportResult {
    let st = app.state::<AppState>();
    let lib = st.library();
    let mut slugs = Vec::new();
    let mut errors = Vec::new();
    let mut pending = Vec::new();
    for p in paths {
        let label = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let is_zip = p.is_file()
            && p.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| e == "zip" || e == "skill");
        let roots: Result<(Vec<PathBuf>, Option<PathBuf>), String> = if is_zip {
            let tmp = st.paths.tmp.join(format!("zip-{}", fsutil::now_ms()));
            zipio::extract(p, &tmp).map(|r| (r, Some(tmp)))
        } else if p.is_file() && label.eq_ignore_ascii_case("SKILL.md") {
            Ok((p.parent().map(|d| vec![d.to_path_buf()]).unwrap_or_default(), None))
        } else if p.is_file() && is_markdown(p) {
            let tmp = st.paths.tmp.join(format!("md-{}", fsutil::now_ms()));
            markdown_root(p, &tmp).map(|r| (vec![r], Some(tmp)))
        } else if p.is_dir() {
            let r = zipio::find_skill_roots(p, 2);
            if r.is_empty() {
                Err(tr!("SKILL.md가 있는 폴더를 찾지 못했어요", "No folder with a SKILL.md was found"))
            } else {
                Ok((r, None))
            }
        } else if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            Err(tr!("JSON 백업은 라이브러리의 가져오기 › JSON으로 열어 주세요", "Open JSON backups with Import › JSON in the library"))
        } else {
            Err(tr!("폴더, ZIP, .skill, .md 파일만 가져올 수 있어요", "Only folders, ZIP, .skill and .md files can be imported"))
        };
        match roots {
            Ok((roots, tmp)) => {
                // 저장하기 직전에 보안 검사를 해요. SAFE만 바로 들어가고, 나머지는 확인을 기다려요.
                let g = st.security.import_roots(&st.paths.tmp, &lib, &roots, &label, None);
                slugs.extend(g.slugs);
                errors.extend(g.errors);
                pending.extend(g.pending);
                if let Some(t) = tmp {
                    let _ = std::fs::remove_dir_all(t);
                }
            }
            Err(e) => errors.push(format!("{label}: {e}")),
        }
    }
    ImportResult { slugs, errors, pending, snapshot: emit_snapshot(app) }
}

#[tauri::command]
pub async fn import_pick(app: AppHandle, kind: String) -> Res<Option<ImportResult>> {
    let d = app.dialog().file().set_title(tr!("스킬 가져오기", "Import skills"));
    let filter = match kind.as_str() {
        "zip" => Some((tr!("스킬 ZIP", "Skill ZIP"), &["zip", "skill"][..])),
        "md" => Some((tr!("마크다운 파일", "Markdown file"), &["md", "markdown"][..])),
        "file" => Some((tr!("스킬 파일 (ZIP · .skill · .md)", "Skill files (ZIP · .skill · .md)"), &["zip", "skill", "md", "markdown"][..])),
        _ => None,
    };
    let picked: Option<Vec<PathBuf>> = if let Some((label, exts)) = filter {
        d.add_filter(label, exts)
            .blocking_pick_files()
            .map(|v| v.into_iter().filter_map(|f| f.into_path().ok()).collect())
    } else {
        d.blocking_pick_folder().and_then(|f| f.into_path().ok()).map(|p| vec![p])
    };
    Ok(picked.map(|paths| import_paths_inner(&app, &paths)))
}

#[tauri::command]
pub async fn import_paths(app: AppHandle, paths: Vec<String>) -> Res<ImportResult> {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    Ok(import_paths_inner(&app, &paths))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupExport {
    path: String,
    count: usize,
    bytes: u64,
    /// 비밀값·경로를 가린 파일 (`스킬/파일`)
    redacted: Vec<String>,
    /// 담지 않은 파일
    omitted: Vec<String>,
    errors: Vec<String>,
}

/// 고른 스킬을 JSON 백업 파일 하나로 저장해요. 저장 위치를 물어보고, 취소하면 `None`이에요.
#[tauri::command]
pub async fn backup_export(app: AppHandle, st: State<'_, AppState>, slugs: Vec<String>) -> Res<Option<BackupExport>> {
    let lib = st.library();
    let scrub = backup::Scrubber::new(&st.env.home, &lib.dir);
    let (made, errors) = backup::export(&lib, &slugs, &scrub, fsutil::now_ms())?;
    let day = &made.exported_at[..10];
    let mut d = app
        .dialog()
        .file()
        .set_title(tr!("JSON 백업 저장", "Save JSON backup"))
        .set_file_name(format!("skills-library-backup-{day}.json"))
        .add_filter("JSON", &["json"]);
    if let Ok(dl) = app.path().download_dir() {
        d = d.set_directory(dl);
    }
    let Some(out) = d.blocking_save_file().and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let out = if out.extension().is_none() { out.with_extension("json") } else { out };
    let bytes = backup::write(&made, &out)?;
    let list = |pick: fn(&backup::BackupSkill) -> &Vec<String>| {
        made.skills.iter().flat_map(|s| pick(s).iter().map(move |f| format!("{}/{f}", s.slug))).collect()
    };
    Ok(Some(BackupExport {
        path: out.to_string_lossy().into(),
        count: made.skills.len(),
        bytes,
        redacted: list(|s| &s.redacted),
        omitted: list(|s| &s.omitted),
        errors,
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPlan {
    name: String,
    exported_at: String,
    items: Vec<BackupItem>,
    errors: Vec<String>,
}

/// JSON 백업을 골라 검증하고 스킬마다 보안 검사한 미리보기를 돌려줘요. 아직 라이브러리에는 아무것도 넣지 않아요.
#[tauri::command]
pub async fn backup_pick(app: AppHandle, st: State<'_, AppState>) -> Res<Option<BackupPlan>> {
    let picked = app
        .dialog()
        .file()
        .set_title(tr!("JSON 백업 가져오기", "Import JSON backup"))
        .add_filter("JSON", &["json"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok());
    let Some(path) = picked else {
        return Ok(None);
    };
    let read = backup::read(&path)?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (items, errors) = st.security.stage_backup(&st.paths.tmp, &st.library(), &read, &name, &st.paths.trash);
    Ok(Some(BackupPlan { name, exported_at: read.exported_at, items, errors }))
}

/// 미리보기에서 고른 대로 백업을 되돌려요. CAUTION · BLOCK은 다른 가져오기처럼 `pending`으로 확인을 기다려요.
#[tauri::command]
pub async fn backup_apply(app: AppHandle, st: State<'_, AppState>, choices: Vec<(String, backup::Choice)>) -> Res<ImportResult> {
    let g = st.security.apply_backup(&st.library(), &choices);
    Ok(ImportResult { slugs: g.slugs, errors: g.errors, pending: g.pending, snapshot: emit_snapshot(&app) })
}

/// Claude 앱에 올릴 ZIP을 만들어요. 저장 위치를 물어보고, 내보낸 내용을 기록해요.
#[tauri::command]
pub async fn export_zip(app: AppHandle, st: State<'_, AppState>, slug: String, force: Option<bool>) -> Res<Option<String>> {
    let lib = st.library();
    if !lib.exists(&slug) {
        return Err(tr!("라이브러리에 그 스킬이 없어요", "That skill is not in the library"));
    }
    // Claude 앱에 올리는 것도 설치예요. BLOCK 판정이면 경고를 보고 진행한 경우에만 만들어요.
    if let Err(e) = st.security.guard_install(&lib, &slug, force.unwrap_or(false)) {
        emit_snapshot(&app);
        return Err(e);
    }
    let mut d = app.dialog().file().set_title(tr!("Claude 앱용 ZIP 저장", "Save ZIP for the Claude app")).set_file_name(format!("{slug}.zip")).add_filter("ZIP", &["zip"]);
    if let Ok(dl) = app.path().download_dir() {
        d = d.set_directory(dl);
    }
    let Some(out) = d.blocking_save_file().and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let out = if out.extension().is_none() { out.with_extension("zip") } else { out };
    zipio::export(&lib.path(&slug), &slug, &out).map_err(|e| tr!("ZIP을 만들지 못했어요 — {e}", "Could not create the ZIP — {e}"))?;
    let hash = fsutil::hash_dir(&lib.path(&slug)).unwrap_or_default();
    {
        let mut g = st.lock();
        g.manifest.set(CLAUDE_APP, &slug, &hash, fsutil::now_ms());
        st.save_manifest_locked(&g);
    }
    emit_snapshot(&app);
    let _ = app.opener().reveal_item_in_dir(&out);
    Ok(Some(out.to_string_lossy().into()))
}

fn pick_folder(app: &AppHandle, title: &str) -> Option<PathBuf> {
    app.dialog().file().set_title(title).blocking_pick_folder().and_then(|f| f.into_path().ok())
}

fn folder_label(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().into())
}

/// 정리 미리보기: 무엇을 맞추고 옮길지 보여줘요. 아무것도 바꾸지 않아요.
#[tauri::command]
pub async fn cleanup_plan(st: State<'_, AppState>) -> Res<cleanup::Plan> {
    Ok(st.with_ops(|ctx, targets, _| cleanup::plan(ctx.lib, targets, ctx.man, &st.env)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    report: cleanup::Report,
    settings: Settings,
    snapshot: Snapshot,
}

/// 정리 실행. 예전 위치가 비면 그 설치 위치는 꺼요 (다시 켤 수 있어요).
#[tauri::command]
pub async fn cleanup_apply(app: AppHandle, st: State<'_, AppState>, choices: cleanup::Choices) -> Res<CleanupResult> {
    let report = st.with_ops(|ctx, targets, _| cleanup::apply(ctx, targets, &choices));
    if choices.legacy && report.legacy_emptied {
        let (old, new) = {
            let mut g = st.lock();
            let old = g.settings.clone();
            if let Some(t) = g.settings.targets.iter_mut().find(|t| t.id == cleanup::LEGACY_FROM) {
                t.enabled = false;
            }
            (old, g.settings.clone())
        };
        st.save_settings()?;
        apply::apply(&app, &old, &new);
    }
    Ok(CleanupResult { report, settings: st.settings(), snapshot: emit_snapshot(&app) })
}

/// 프로젝트 폴더를 골라 설치 위치로 추가해요.
/// agents: 쉼표로 나눈 claude-code, codex, gemini, grok, antigravity, cursor, windsurf (예전 값 "both"는 Claude Code + Codex)
#[tauri::command]
pub async fn target_add_project(app: AppHandle, st: State<'_, AppState>, agent: String) -> Res<Option<Settings>> {
    let mut agents: Vec<Agent> = Vec::new();
    for a in agent.split(',').map(str::trim) {
        if a == "both" {
            agents.extend([Agent::ClaudeCode, Agent::Codex]);
        } else if let Some(x) = Agent::from_id(a) {
            agents.push(x);
        }
    }
    if agents.is_empty() {
        return Err(tr!("에이전트를 하나 이상 골라 주세요", "Pick at least one agent"));
    }
    let Some(dir) = pick_folder(&app, &tr!("프로젝트 폴더 고르기", "Choose a project folder")) else { return Ok(None) };
    let label = folder_label(&dir);
    let (old, new, added) = {
        let mut g = st.lock();
        let old = g.settings.clone();
        let mut added = 0;
        for a in agents {
            let path = dir.join(a.project_subdir());
            let name = format!("{label} · {}", a.label());
            if g.settings.add_target(&name, a, &path.to_string_lossy()).is_some() {
                added += 1;
            }
        }
        (old, g.settings.clone(), added)
    };
    if added == 0 {
        return Err(tr!("이미 추가된 프로젝트예요", "That project is already added"));
    }
    st.save_settings()?;
    apply::apply(&app, &old, &new);
    Ok(Some(new))
}

/// 설치 위치 폴더를 바꿔요.
#[tauri::command]
pub async fn target_pick_path(app: AppHandle, st: State<'_, AppState>, id: String) -> Res<Option<Settings>> {
    let Some(dir) = pick_folder(&app, &tr!("스킬 폴더 고르기", "Choose a skills folder")) else { return Ok(None) };
    let (old, new) = {
        let mut g = st.lock();
        let old = g.settings.clone();
        let mut s = old.clone();
        let t = s.targets.iter_mut().find(|t| t.id == id).ok_or_else(|| tr!("그 설치 위치를 찾지 못했어요", "Could not find that install location"))?;
        t.path = dir.to_string_lossy().into();
        s.sanitize();
        g.manifest.remove_target(&id);
        g.settings = s;
        st.save_manifest_locked(&g);
        (old, g.settings.clone())
    };
    st.save_settings()?;
    apply::apply(&app, &old, &new);
    Ok(Some(new))
}

/// 기본 경로로 되돌려요 (기본 대상만).
#[tauri::command]
pub async fn target_reset_path(app: AppHandle, st: State<'_, AppState>, id: String) -> Res<Settings> {
    let def = skillslib_core::targets::builtin_targets().into_iter().find(|t| t.id == id).ok_or_else(|| tr!("기본 설치 위치가 아니에요", "Not a built-in install location"))?;
    let (old, new) = {
        let mut g = st.lock();
        let old = g.settings.clone();
        if let Some(t) = g.settings.targets.iter_mut().find(|t| t.id == id) {
            t.path = def.path;
        }
        g.manifest.remove_target(&id);
        st.save_manifest_locked(&g);
        (old, g.settings.clone())
    };
    st.save_settings()?;
    apply::apply(&app, &old, &new);
    Ok(new)
}

/// 설치 위치를 목록에서 빼요. 폴더 안의 스킬은 그대로 둬요.
#[tauri::command]
pub async fn target_remove(app: AppHandle, st: State<'_, AppState>, id: String) -> Res<Settings> {
    let (old, new) = {
        let mut g = st.lock();
        let old = g.settings.clone();
        if old.target(&id).is_some_and(|t| t.builtin) {
            return Err(tr!("기본 설치 위치는 끌 수만 있어요", "Built-in install locations can only be turned off"));
        }
        g.settings.targets.retain(|t| t.id != id);
        g.manifest.remove_target(&id);
        st.save_manifest_locked(&g);
        (old, g.settings.clone())
    };
    st.save_settings()?;
    apply::apply(&app, &old, &new);
    Ok(new)
}

/// 라이브러리 폴더를 바꿔요. 새 폴더가 비어 있으면 지금 스킬을 복사해 가요.
#[tauri::command]
pub async fn library_change_dir(app: AppHandle, st: State<'_, AppState>) -> Res<Option<Settings>> {
    let Some(dir) = pick_folder(&app, &tr!("라이브러리 폴더 고르기", "Choose a library folder")) else { return Ok(None) };
    let cur = st.library_dir(&st.settings());
    if dir == cur {
        return Ok(Some(st.settings()));
    }
    if dir.starts_with(&cur) {
        return Err(tr!("지금 라이브러리 폴더 안쪽은 고를 수 없어요", "You cannot pick a folder inside the current library folder"));
    }
    let empty = std::fs::read_dir(&dir).map(|mut r| r.next().is_none()).unwrap_or(true);
    if empty && cur.is_dir() {
        fsutil::copy_tree(&cur, &dir).map_err(|e| tr!("스킬을 새 폴더로 복사하지 못했어요 — {e}", "Could not copy skills to the new folder — {e}"))?;
    }
    settings_set(app.clone(), st, serde_json::json!({ "libraryDir": dir.to_string_lossy() })).await.map(Some)
}

#[tauri::command]
pub async fn open_path(app: AppHandle, path: String) -> Res<()> {
    let p = PathBuf::from(&path);
    if p.is_dir() {
        app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
    } else if p.exists() {
        app.opener().reveal_item_in_dir(&p).map_err(|e| e.to_string())
    } else if let Some(parent) = p.ancestors().find(|a| a.is_dir()) {
        app.opener().open_path(parent.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    } else {
        Err(tr!("폴더가 아직 없어요", "The folder does not exist yet"))
    }
}

#[tauri::command]
pub async fn open_skill_dir(app: AppHandle, st: State<'_, AppState>, slug: String) -> Res<()> {
    let p = st.library().path(&slug);
    open_path(app, p.to_string_lossy().into()).await
}

#[tauri::command]
pub async fn open_special(app: AppHandle, st: State<'_, AppState>, which: String) -> Res<()> {
    let p = match which.as_str() {
        "data" => st.paths.data.clone(),
        "trash" => st.paths.trash.clone(),
        _ => st.library_dir(&st.settings()),
    };
    let _ = std::fs::create_dir_all(&p);
    open_path(app, p.to_string_lossy().into()).await
}

#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> Res<()> {
    if !url.starts_with("https://") {
        return Err(tr!("https 주소만 열 수 있어요", "Only https URLs can be opened"));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn win_minimize(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window(windows::MAIN) {
        w.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn win_toggle_maximize(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window(windows::MAIN) {
        if w.is_maximized().unwrap_or(false) {
            w.unmaximize().map_err(|e| e.to_string())?;
        } else {
            w.maximize().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn win_close(app: AppHandle) -> Res<()> {
    if let Some(w) = app.get_webview_window(windows::MAIN) {
        w.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 단축키 녹음 시작: 전역 단축키를 모두 풀어요.
#[tauri::command]
pub async fn hotkey_suspend(app: AppHandle) -> Res<()> {
    hotkeys::suspend(&app);
    Ok(())
}

/// 단축키 녹음 끝(취소 포함): 지금 설정으로 다시 등록해요.
#[tauri::command]
pub async fn hotkey_resume(app: AppHandle) -> Res<Option<String>> {
    Ok(hotkeys::resume(&app))
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<Option<UpdateInfo>> {
    updater::check(&app).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Res<()> {
    updater::install(&app).await
}
