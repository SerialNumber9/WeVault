use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Document,
    Spreadsheet,
    Presentation,
    Archive,
    Video,
    Image,
    Audio,
    CodeOrInstaller,
    Other,
}

impl FileCategory {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "wps" | "odt" | "epub" | "pages"
            | "ofd" | "log" => Self::Document,
            "xls" | "xlsx" | "csv" | "et" | "ods" | "numbers" | "tsv" => Self::Spreadsheet,
            "ppt" | "pptx" | "dps" | "odp" | "key" => Self::Presentation,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab" => Self::Archive,
            "mp4" | "mov" | "avi" | "mkv" | "wmv" | "flv" | "webm" | "m4v" | "3gp" | "m2ts" => {
                Self::Video
            }
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" | "heic"
            | "ico" | "psd" | "ai" => Self::Image,
            "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" | "silk" | "amr" => Self::Audio,
            "exe" | "msi" | "apk" | "dmg" | "pkg" | "bat" | "ps1" | "sh" | "py" | "js" | "jsx"
            | "ts" | "tsx" | "rs" | "go" | "java" | "c" | "cpp" | "h" | "hpp" | "cs" | "json"
            | "yaml" | "yml" | "xml" | "html" | "css" | "sql" | "toml" | "ini" => {
                Self::CodeOrInstaller
            }
            _ => Self::Other,
        }
    }

    pub fn as_key(&self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Spreadsheet => "spreadsheet",
            Self::Presentation => "presentation",
            Self::Archive => "archive",
            Self::Video => "video",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::CodeOrInstaller => "code_or_installer",
            Self::Other => "other",
        }
    }

    pub fn folder_name_from_key(key: &str) -> &'static str {
        match key {
            "document" => "文档",
            "spreadsheet" => "表格",
            "presentation" => "演示文稿",
            "archive" => "压缩包",
            "video" => "视频",
            "image" => "图片",
            "audio" => "音频",
            "code_or_installer" => "代码与安装包",
            _ => "其他",
        }
    }

    pub fn label_from_key(key: &str) -> &'static str {
        Self::folder_name_from_key(key)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedAccount {
    pub account_id: String,
    pub display_name: String,
    pub version: String, // "4.x" | "3.x" | "wecom" | "custom"
    pub root_path: String,
    pub file_dir: Option<String>,
    pub video_dir: Option<String>,
    pub file_count: usize,
    pub video_count: usize,
    pub total_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeChatDetectionResult {
    pub detected_roots: Vec<String>,
    pub accounts: Vec<DetectedAccount>,
    pub detection_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRecord {
    pub id: i64,
    pub current_path: String,
    pub original_path: String,
    pub file_name: String,
    pub extension: String,
    pub category: String,
    pub size_bytes: u64,
    pub quick_hash: Option<String>,
    pub sha256: Option<String>,
    pub modified_at: i64,
    pub created_at: i64,
    pub location_status: String, // "wechat" | "archived" | "quarantined"
    pub source_account: String,
    pub source_channel: String, // "chat_file" | "chat_video" | "archive"
    pub source_label: String,
    /// Reserved extension fields for future WeChat 4.x local DB chat/contact resolver
    pub source_contact: Option<String>,
    pub source_chat_name: Option<String>,
    pub source_chat_type: Option<String>,
    pub tags: Vec<String>,
    pub content_snippet: Option<String>,
    pub match_snippet: Option<String>,
    pub archived_at: Option<i64>,
    pub batch_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub name_keywords: Vec<String>,
    pub extensions: Vec<String>,
    pub assign_source_label: Option<String>,
    pub assign_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub wechat_roots: Vec<String>,
    pub archive_root: String,
    pub quarantine_root: String,
    pub overdue_days: u32,
    pub include_videos: bool,
    pub move_mode: String,          // "move" | "copy"
    pub duplicate_strategy: String, // "skip_keep_source" | "dedup_quarantine_source" | "archive_anyway"
    pub account_aliases: HashMap<String, String>,
    pub auto_scan_on_startup: bool,
    #[serde(default = "default_true")]
    pub enable_content_index: bool,
    #[serde(default)]
    pub clean_empty_dirs: bool,
    #[serde(default = "default_schedule_mode")]
    pub auto_archive_schedule: String, // "off" | "every_6h" | "daily" | "weekly"
    #[serde(default = "default_schedule_hour")]
    pub auto_archive_hour: u8,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_theme")]
    pub theme: String, // "light" | "dark" | "system"
    #[serde(default = "default_archive_template")]
    pub archive_template: String, // "category_month" | "month_category" | "account_category_month" | "source_month" | "month_only"
    #[serde(default = "default_true")]
    pub enable_live_watcher: bool,
    #[serde(default)]
    pub launch_on_startup: bool,
}

fn default_true() -> bool {
    true
}
fn default_schedule_mode() -> String {
    "off".to_string()
}
fn default_schedule_hour() -> u8 {
    21
}
fn default_theme() -> String {
    "light".to_string()
}
fn default_archive_template() -> String {
    "category_month".to_string()
}

impl AppSettings {
    pub fn default_with_dirs(default_archive: String, default_quarantine: String) -> Self {
        Self {
            wechat_roots: Vec::new(),
            archive_root: default_archive,
            quarantine_root: default_quarantine,
            overdue_days: 30,
            include_videos: true,
            move_mode: "move".to_string(),
            duplicate_strategy: "skip_keep_source".to_string(),
            account_aliases: HashMap::new(),
            auto_scan_on_startup: true,
            enable_content_index: true,
            clean_empty_dirs: false,
            auto_archive_schedule: "off".to_string(),
            auto_archive_hour: 21,
            minimize_to_tray: true,
            theme: "light".to_string(),
            archive_template: "category_month".to_string(),
            enable_live_watcher: true,
            launch_on_startup: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchFilter {
    pub query: Option<String>,
    pub search_content: Option<bool>,
    pub category: Option<String>,
    pub location_status: Option<String>, // "all" | "wechat" | "archived" | "quarantined"
    pub source_account: Option<String>,
    pub source_channel: Option<String>,
    pub source_label: Option<String>,
    pub tag: Option<String>,
    pub time_from: Option<i64>,
    pub time_to: Option<i64>,
    pub sort_by: Option<String>,  // "modified_at" | "size_bytes" | "file_name"
    pub sort_dir: Option<String>, // "asc" | "desc"
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub items: Vec<FileRecord>,
    pub total: usize,
    pub total_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceFacets {
    pub accounts: Vec<String>,
    pub labels: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryStat {
    pub category: String,
    pub label: String,
    pub count: usize,
    pub total_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyStat {
    pub month: String, // "2026-12"
    pub wechat_bytes: u64,
    pub archived_bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_files: usize,
    pub total_size: u64,
    pub wechat_files: usize,
    pub wechat_size: u64,
    pub archived_files: usize,
    pub archived_size: u64,
    pub quarantined_files: usize,
    pub quarantined_size: u64,
    pub overdue_files: usize,
    pub overdue_size: u64,
    pub duplicate_groups: usize,
    pub duplicate_reclaimable_size: u64,
    pub content_indexed_files: usize,
    pub categories: Vec<CategoryStat>,
    pub monthly_trend: Vec<MonthlyStat>,
    pub top_largest_files: Vec<FileRecord>,
    pub last_scan_at: Option<i64>,
    pub last_auto_archive_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskProgress {
    pub task: String,  // "scan" | "archive" | "dedup"
    pub phase: String, // human-readable stage
    pub current: usize,
    pub total: usize,
    pub detail: String,
    pub percent: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub scanned_wechat_files: usize,
    pub scanned_archived_files: usize,
    pub newly_indexed: usize,
    pub updated: usize,
    pub removed_missing: usize,
    pub hashed_files: usize,
    pub content_indexed: usize,
    pub rules_applied: usize,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePreviewItem {
    pub file_id: i64,
    pub file_name: String,
    pub category: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub source_label: String,
    pub src_path: String,
    pub dst_path: String,
    pub is_duplicate_in_archive: bool,
    pub existing_archive_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePreview {
    pub overdue_days: u32,
    pub target_root: String,
    pub move_mode: String,
    pub duplicate_strategy: String,
    pub total_candidates: usize,
    pub total_size: u64,
    pub duplicate_count: usize,
    pub duplicate_size: u64,
    pub items: Vec<ArchivePreviewItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveResult {
    pub batch_id: String,
    pub moved_count: usize,
    pub copied_count: usize,
    pub skipped_duplicate_count: usize,
    pub quarantined_duplicate_count: usize,
    pub failed_count: usize,
    pub cleaned_empty_dirs: usize,
    pub total_bytes_processed: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationBatch {
    pub batch_id: String,
    pub created_at: i64,
    pub mode: String,
    pub trigger_source: String, // "manual" | "auto"
    pub overdue_days: u32,
    pub target_root: String,
    pub moved_count: usize,
    pub skipped_duplicate_count: usize,
    pub failed_count: usize,
    pub total_bytes: u64,
    pub status: String, // "completed" | "rolled_back" | "partial"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackResult {
    pub batch_id: String,
    pub restored_count: usize,
    pub failed_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateItem {
    pub file_id: i64,
    pub file_name: String,
    pub current_path: String,
    pub location_status: String,
    pub source_label: String,
    pub modified_at: i64,
    pub size_bytes: u64,
    pub recommended_keep: bool,
    pub already_hardlinked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size_bytes: u64,
    pub reclaimable_bytes: u64,
    pub category: String,
    pub items: Vec<DuplicateItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupSummary {
    pub group_count: usize,
    pub total_duplicate_files: usize,
    pub reclaimable_bytes: u64,
    pub groups: Vec<DuplicateGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DedupActionResult {
    pub processed_count: usize,
    pub freed_bytes: u64,
    pub failed_count: usize,
    pub action: String, // "hardlink" | "quarantine" | "trash"
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePreviewData {
    pub file_id: i64,
    pub kind: String, // "image" | "text" | "none"
    pub content: Option<String>,
    pub truncated: bool,
    pub duplicate_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineActionResult {
    pub processed_count: usize,
    pub bytes: u64,
    pub failed_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleApplySummary {
    pub matched_files: usize,
    pub updated_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheFolderItem {
    pub id: String,
    pub account_name: String,
    pub category_label: String,
    pub path: String,
    pub file_count: usize,
    pub size_bytes: u64,
    pub safety_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheCleanResult {
    pub cleaned_files: usize,
    pub freed_bytes: u64,
    pub failed_count: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveWatcherStatus {
    pub active: bool,
    pub watched_dirs: usize,
    pub last_event_file: Option<String>,
}
