export interface DetectedAccount {
  account_id: string;
  display_name: string;
  version: string; // "4.x" | "3.x" | "wecom" | "custom"
  root_path: string;
  file_dir: string | null;
  video_dir: string | null;
  file_count: number;
  video_count: number;
  total_size: number;
}

export interface WeChatDetectionResult {
  detected_roots: string[];
  accounts: DetectedAccount[];
  detection_notes: string[];
}

export interface FileRecord {
  id: number;
  current_path: string;
  original_path: string;
  file_name: string;
  extension: string;
  category: string;
  size_bytes: number;
  quick_hash: string | null;
  sha256: string | null;
  modified_at: number;
  created_at: number;
  location_status: "wechat" | "archived" | "quarantined" | string;
  source_account: string;
  source_channel: string;
  source_label: string;
  source_contact: string | null;
  source_chat_name: string | null;
  source_chat_type: string | null;
  tags: string[];
  content_snippet: string | null;
  match_snippet: string | null;
  archived_at: number | null;
  batch_id: string | null;
}

export interface FileRule {
  id: string;
  name: string;
  enabled: boolean;
  name_keywords: string[];
  extensions: string[];
  assign_source_label: string | null;
  assign_tags: string[];
}

export interface AppSettings {
  wechat_roots: string[];
  archive_root: string;
  quarantine_root: string;
  overdue_days: number;
  include_videos: boolean;
  move_mode: "move" | "copy" | string;
  duplicate_strategy:
    | "skip_keep_source"
    | "dedup_quarantine_source"
    | "archive_anyway"
    | string;
  account_aliases: Record<string, string>;
  auto_scan_on_startup: boolean;
  enable_content_index: boolean;
  clean_empty_dirs: boolean;
  auto_archive_schedule: "off" | "every_6h" | "daily" | "weekly" | string;
  auto_archive_hour: number;
  minimize_to_tray: boolean;
  theme: "light" | "dark" | "system" | string;
  archive_template:
    | "category_month"
    | "month_category"
    | "account_category_month"
    | "source_month"
    | "month_only"
    | string;
  enable_live_watcher: boolean;
  launch_on_startup: boolean;
}

export interface SearchFilter {
  query?: string;
  search_content?: boolean;
  category?: string;
  location_status?: string;
  source_account?: string;
  source_channel?: string;
  source_label?: string;
  tag?: string;
  time_from?: number;
  time_to?: number;
  sort_by?: "modified_at" | "size_bytes" | "file_name";
  sort_dir?: "asc" | "desc";
  limit?: number;
  offset?: number;
}

export interface SearchResult {
  items: FileRecord[];
  total: number;
  total_size: number;
}

export interface SourceFacets {
  accounts: string[];
  labels: string[];
  tags: string[];
}

export interface CategoryStat {
  category: string;
  label: string;
  count: number;
  total_size: number;
}

export interface MonthlyStat {
  month: string;
  wechat_bytes: number;
  archived_bytes: number;
  file_count: number;
}

export interface DashboardStats {
  total_files: number;
  total_size: number;
  wechat_files: number;
  wechat_size: number;
  archived_files: number;
  archived_size: number;
  quarantined_files: number;
  quarantined_size: number;
  overdue_files: number;
  overdue_size: number;
  duplicate_groups: number;
  duplicate_reclaimable_size: number;
  content_indexed_files: number;
  categories: CategoryStat[];
  monthly_trend: MonthlyStat[];
  top_largest_files: FileRecord[];
  last_scan_at: number | null;
  last_auto_archive_at: number | null;
}

export interface TaskProgress {
  task: string;
  phase: string;
  current: number;
  total: number;
  detail: string;
  percent: number;
}

export interface ScanSummary {
  scanned_wechat_files: number;
  scanned_archived_files: number;
  newly_indexed: number;
  updated: number;
  removed_missing: number;
  hashed_files: number;
  content_indexed: number;
  rules_applied: number;
  duration_ms: number;
}

export interface ArchivePreviewItem {
  file_id: number;
  file_name: string;
  category: string;
  size_bytes: number;
  modified_at: number;
  source_label: string;
  src_path: string;
  dst_path: string;
  is_duplicate_in_archive: boolean;
  existing_archive_path: string | null;
}

export interface ArchivePreview {
  overdue_days: number;
  target_root: string;
  move_mode: string;
  duplicate_strategy: string;
  total_candidates: number;
  total_size: number;
  duplicate_count: number;
  duplicate_size: number;
  items: ArchivePreviewItem[];
}

export interface ArchiveResult {
  batch_id: string;
  moved_count: number;
  copied_count: number;
  skipped_duplicate_count: number;
  quarantined_duplicate_count: number;
  failed_count: number;
  cleaned_empty_dirs: number;
  total_bytes_processed: number;
  errors: string[];
}

export interface MigrationBatch {
  batch_id: string;
  created_at: number;
  mode: string;
  trigger_source: string;
  overdue_days: number;
  target_root: string;
  moved_count: number;
  skipped_duplicate_count: number;
  failed_count: number;
  total_bytes: number;
  status: string;
}

export interface RollbackResult {
  batch_id: string;
  restored_count: number;
  failed_count: number;
  errors: string[];
}

export interface DuplicateItem {
  file_id: number;
  file_name: string;
  current_path: string;
  location_status: string;
  source_label: string;
  modified_at: number;
  size_bytes: number;
  recommended_keep: boolean;
  already_hardlinked: boolean;
}

export interface DuplicateGroup {
  sha256: string;
  size_bytes: number;
  reclaimable_bytes: number;
  category: string;
  items: DuplicateItem[];
}

export interface DedupSummary {
  group_count: number;
  total_duplicate_files: number;
  reclaimable_bytes: number;
  groups: DuplicateGroup[];
}

export interface DedupActionResult {
  processed_count: number;
  freed_bytes: number;
  failed_count: number;
  action: string;
  errors: string[];
}

export interface FilePreviewData {
  file_id: number;
  kind: "image" | "text" | "none" | string;
  content: string | null;
  truncated: boolean;
  duplicate_count: number;
}

export interface QuarantineActionResult {
  processed_count: number;
  bytes: number;
  failed_count: number;
  errors: string[];
}

export interface RuleApplySummary {
  matched_files: number;
  updated_files: number;
}

export interface CacheFolderItem {
  id: string;
  account_name: string;
  category_label: string;
  path: string;
  file_count: number;
  size_bytes: number;
  safety_note: string;
}

export interface CacheCleanResult {
  cleaned_files: number;
  freed_bytes: number;
  failed_count: number;
  errors: string[];
}

export interface LiveWatcherStatus {
  active: boolean;
  watched_dirs: number;
  last_event_file: string | null;
}

export type NavTab =
  | "dashboard"
  | "explorer"
  | "archive"
  | "dedup"
  | "rules"
  | "settings";
