use crate::archiver;
use crate::autostart;
use crate::cleaner;
use crate::db::Database;
use crate::dedup;
use crate::detector::{detect_wechat_storage, get_documents_dir, normalize_windows_path};
use crate::extractor::build_file_preview;
use crate::models::{
    AppSettings, ArchivePreview, ArchiveResult, CacheCleanResult, CacheFolderItem, DashboardStats,
    DedupActionResult, DedupSummary, FilePreviewData, FileRecord, FileRule, LiveWatcherStatus,
    MigrationBatch, QuarantineActionResult, RollbackResult, RuleApplySummary, ScanSummary,
    SearchFilter, SearchResult, SourceFacets, WeChatDetectionResult,
};
use crate::quarantine;
use crate::rules;
use crate::scanner;
use crate::watcher::{self, SharedWatcher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub watcher: SharedWatcher,
    pub default_archive_dir: String,
    pub default_quarantine_dir: String,
}

impl AppState {
    pub fn default_settings(&self) -> AppSettings {
        AppSettings::default_with_dirs(
            self.default_archive_dir.clone(),
            self.default_quarantine_dir.clone(),
        )
    }

    pub fn load_settings(&self) -> Result<AppSettings, String> {
        self.db.load_settings(self.default_settings())
    }

    pub fn load_rules(&self) -> Result<Vec<FileRule>, String> {
        self.db.load_rules(rules::default_rules())
    }
}

pub fn build_default_dirs() -> (String, String) {
    let base = get_documents_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let vault = base.join("WeVaultArchive");
    let quarantine = vault.join(".wevault_quarantine");
    (
        normalize_windows_path(&vault),
        normalize_windows_path(&quarantine),
    )
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.load_settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.db.save_settings(&settings)?;
    let _ = autostart::set_launch_on_startup(settings.launch_on_startup);
    watcher::reload_live_watcher(&app, &state.watcher);
    Ok(settings)
}

#[tauri::command]
pub fn get_watcher_status(state: State<'_, AppState>) -> LiveWatcherStatus {
    watcher::get_watcher_status(&state.watcher)
}

#[tauri::command]
pub fn get_rules(state: State<'_, AppState>) -> Result<Vec<FileRule>, String> {
    state.load_rules()
}

#[tauri::command]
pub fn save_rules(
    state: State<'_, AppState>,
    rules_list: Vec<FileRule>,
) -> Result<Vec<FileRule>, String> {
    state.db.save_rules(&rules_list)?;
    Ok(rules_list)
}

#[tauri::command]
pub async fn apply_rules_all(state: State<'_, AppState>) -> Result<RuleApplySummary, String> {
    let db = state.db.clone();
    let active_rules = state.load_rules()?;
    tauri::async_runtime::spawn_blocking(move || rules::apply_rules_to_all_files(&db, &active_rules))
        .await
        .map_err(|e| format!("规则执行线程异常: {}", e))?
}

#[tauri::command]
pub async fn detect_wechat(state: State<'_, AppState>) -> Result<WeChatDetectionResult, String> {
    let settings = state.load_settings()?;
    tauri::async_runtime::spawn_blocking(move || {
        detect_wechat_storage(&settings.wechat_roots, &settings.account_aliases)
    })
    .await
    .map_err(|e| format!("探测线程异常: {}", e))
}

#[tauri::command]
pub async fn scan_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ScanSummary, String> {
    let db = state.db.clone();
    let settings = state.load_settings()?;
    let active_rules = state.load_rules()?;

    tauri::async_runtime::spawn_blocking(move || {
        scanner::scan_and_index(&db, &settings, &active_rules, |progress| {
            let _ = app.emit("wevault://progress", &progress);
        })
    })
    .await
    .map_err(|e| format!("扫描线程异常: {}", e))?
}

#[tauri::command]
pub fn get_dashboard_stats(state: State<'_, AppState>) -> Result<DashboardStats, String> {
    let settings = state.load_settings()?;
    state
        .db
        .get_dashboard_stats(settings.overdue_days, settings.include_videos)
}

#[tauri::command]
pub fn search_files(
    state: State<'_, AppState>,
    filter: SearchFilter,
) -> Result<SearchResult, String> {
    state.db.search_files(&filter)
}

#[tauri::command]
pub fn get_source_facets(state: State<'_, AppState>) -> Result<SourceFacets, String> {
    state.db.get_source_facets()
}

#[tauri::command]
pub fn update_file_metadata(
    state: State<'_, AppState>,
    file_id: i64,
    source_label: Option<String>,
    tags: Option<Vec<String>>,
) -> Result<(), String> {
    state.db.update_file_metadata(file_id, source_label, tags)
}

#[tauri::command]
pub fn batch_update_metadata(
    state: State<'_, AppState>,
    file_ids: Vec<i64>,
    source_label: Option<String>,
    add_tags: Vec<String>,
) -> Result<usize, String> {
    state
        .db
        .batch_update_metadata(&file_ids, source_label.as_deref(), &add_tags)
}

#[tauri::command]
pub async fn get_file_preview(
    state: State<'_, AppState>,
    file_id: i64,
) -> Result<FilePreviewData, String> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(rec) = db.get_file_by_id(file_id)? else {
            return Err("文件记录不存在".to_string());
        };
        let path = Path::new(&rec.current_path);
        let (kind, content, truncated) = if path.exists() {
            build_file_preview(path, &rec.extension, rec.content_snippet.as_deref())
        } else {
            ("none".to_string(), None, false)
        };
        let duplicate_count = match rec.sha256.as_deref() {
            Some(h) => db.count_duplicates_for_hash(h).unwrap_or(0),
            None => 0,
        };
        Ok(FilePreviewData {
            file_id,
            kind,
            content,
            truncated,
            duplicate_count,
        })
    })
    .await
    .map_err(|e| format!("预览线程异常: {}", e))?
}

#[tauri::command]
pub async fn preview_archive(
    state: State<'_, AppState>,
    overdue_days: Option<u32>,
    account_filter: Option<String>,
) -> Result<ArchivePreview, String> {
    let db = state.db.clone();
    let settings = state.load_settings()?;
    tauri::async_runtime::spawn_blocking(move || {
        archiver::preview_overdue_archive(&db, &settings, overdue_days, account_filter.as_deref())
    })
    .await
    .map_err(|e| format!("归档预览线程异常: {}", e))?
}

#[tauri::command]
pub async fn execute_archive(
    app: AppHandle,
    state: State<'_, AppState>,
    overdue_days: Option<u32>,
    account_filter: Option<String>,
    selected_file_ids: Option<Vec<i64>>,
) -> Result<ArchiveResult, String> {
    let db = state.db.clone();
    let settings = state.load_settings()?;
    tauri::async_runtime::spawn_blocking(move || {
        archiver::execute_archive(
            &db,
            &settings,
            overdue_days,
            account_filter.as_deref(),
            selected_file_ids,
            "manual",
            |progress| {
                let _ = app.emit("wevault://progress", &progress);
            },
        )
    })
    .await
    .map_err(|e| format!("归档线程异常: {}", e))?
}

#[tauri::command]
pub fn list_migration_batches(state: State<'_, AppState>) -> Result<Vec<MigrationBatch>, String> {
    state.db.list_migration_batches(50)
}

#[tauri::command]
pub async fn rollback_batch(
    state: State<'_, AppState>,
    batch_id: String,
) -> Result<RollbackResult, String> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || archiver::rollback_batch(&db, &batch_id))
        .await
        .map_err(|e| format!("回滚线程异常: {}", e))?
}

#[tauri::command]
pub async fn find_duplicates(
    state: State<'_, AppState>,
    scope: Option<String>,
) -> Result<DedupSummary, String> {
    let db = state.db.clone();
    let s = scope.unwrap_or_else(|| "all".to_string());
    tauri::async_runtime::spawn_blocking(move || dedup::find_duplicates(&db, &s))
        .await
        .map_err(|e| format!("去重分析线程异常: {}", e))?
}

#[tauri::command]
pub async fn cleanup_duplicates(
    state: State<'_, AppState>,
    file_ids: Vec<i64>,
    action: String,
) -> Result<DedupActionResult, String> {
    let db = state.db.clone();
    let settings = state.load_settings()?;
    tauri::async_runtime::spawn_blocking(move || {
        dedup::cleanup_duplicates(&db, &settings, &file_ids, &action)
    })
    .await
    .map_err(|e| format!("去重清理线程异常: {}", e))?
}

#[tauri::command]
pub fn list_quarantined_files(state: State<'_, AppState>) -> Result<Vec<FileRecord>, String> {
    state.db.list_quarantined_files()
}

#[tauri::command]
pub async fn restore_quarantined(
    state: State<'_, AppState>,
    file_ids: Vec<i64>,
) -> Result<QuarantineActionResult, String> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        quarantine::restore_quarantined_files(&db, &file_ids)
    })
    .await
    .map_err(|e| format!("隔离区还原线程异常: {}", e))?
}

#[tauri::command]
pub async fn purge_quarantined(
    state: State<'_, AppState>,
    file_ids: Vec<i64>,
) -> Result<QuarantineActionResult, String> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        quarantine::purge_quarantined_to_trash(&db, &file_ids)
    })
    .await
    .map_err(|e| format!("清理隔离区线程异常: {}", e))?
}

#[tauri::command]
pub async fn scan_wechat_caches(state: State<'_, AppState>) -> Result<Vec<CacheFolderItem>, String> {
    let settings = state.load_settings()?;
    tauri::async_runtime::spawn_blocking(move || cleaner::scan_safe_caches(&settings))
        .await
        .map_err(|e| format!("缓存扫描线程异常: {}", e))
}

#[tauri::command]
pub async fn clean_wechat_caches(paths: Vec<String>) -> Result<CacheCleanResult, String> {
    tauri::async_runtime::spawn_blocking(move || cleaner::clean_safe_cache_paths(&paths))
        .await
        .map_err(|e| format!("缓存清理线程异常: {}", e))
}

#[tauri::command]
pub async fn export_csv(
    state: State<'_, AppState>,
    filter: SearchFilter,
    output_path: String,
) -> Result<usize, String> {
    let db = state.db.clone();
    tauri::async_runtime::spawn_blocking(move || {
        archiver::export_files_csv(&db, &filter, Path::new(&output_path))
    })
    .await
    .map_err(|e| format!("导出 CSV 线程异常: {}", e))?
}

#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("文件不存在: {}", path));
    }
    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()
            .map_err(|e| format!("打开文件失败: {}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("打开文件失败: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("打开文件失败: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    #[cfg(windows)]
    {
        if p.is_dir() {
            Command::new("explorer")
                .arg(&path)
                .spawn()
                .map_err(|e| format!("打开资源管理器失败: {}", e))?;
        } else {
            Command::new("explorer")
                .args(["/select,", &path])
                .spawn()
                .map_err(|e| format!("定位文件失败: {}", e))?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| format!("定位文件失败: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        let target = p.parent().unwrap_or(p);
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {}", e))?;
    }
    Ok(())
}
