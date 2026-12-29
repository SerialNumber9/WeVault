import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { demoMock } from "./demoMock";
import type {
  AppSettings,
  ArchivePreview,
  ArchiveResult,
  CacheCleanResult,
  CacheFolderItem,
  DashboardStats,
  DedupActionResult,
  DedupSummary,
  FilePreviewData,
  FileRecord,
  FileRule,
  LiveWatcherStatus,
  MigrationBatch,
  QuarantineActionResult,
  RollbackResult,
  RuleApplySummary,
  ScanSummary,
  SearchFilter,
  SearchResult,
  SourceFacets,
  TaskProgress,
  WeChatDetectionResult,
} from "./types";

export const isTauriEnv = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const api = {
  getSettings: () =>
    isTauriEnv() ? invoke<AppSettings>("get_settings") : demoMock.getSettings(),
  saveSettings: (settings: AppSettings) =>
    isTauriEnv()
      ? invoke<AppSettings>("save_settings", { settings })
      : demoMock.saveSettings(settings),
  getWatcherStatus: () =>
    isTauriEnv()
      ? invoke<LiveWatcherStatus>("get_watcher_status")
      : demoMock.getWatcherStatus(),
  getRules: () =>
    isTauriEnv() ? invoke<FileRule[]>("get_rules") : demoMock.getRules(),
  saveRules: (rulesList: FileRule[]) =>
    isTauriEnv()
      ? invoke<FileRule[]>("save_rules", { rulesList })
      : demoMock.saveRules(rulesList),
  applyRulesAll: () =>
    isTauriEnv()
      ? invoke<RuleApplySummary>("apply_rules_all")
      : demoMock.applyRulesAll(),
  detectWechat: () =>
    isTauriEnv()
      ? invoke<WeChatDetectionResult>("detect_wechat")
      : demoMock.detectWechat(),
  scanFiles: () =>
    isTauriEnv() ? invoke<ScanSummary>("scan_files") : demoMock.scanFiles(),
  getDashboardStats: () =>
    isTauriEnv()
      ? invoke<DashboardStats>("get_dashboard_stats")
      : demoMock.getDashboardStats(),
  searchFiles: (filter: SearchFilter) =>
    isTauriEnv()
      ? invoke<SearchResult>("search_files", { filter })
      : demoMock.searchFiles(filter),
  getSourceFacets: () =>
    isTauriEnv()
      ? invoke<SourceFacets>("get_source_facets")
      : demoMock.getSourceFacets(),
  updateFileMetadata: (
    fileId: number,
    sourceLabel?: string,
    tags?: string[]
  ) =>
    isTauriEnv()
      ? invoke<void>("update_file_metadata", {
          fileId,
          sourceLabel: sourceLabel ?? null,
          tags: tags ?? null,
        })
      : Promise.resolve(),
  batchUpdateMetadata: (
    fileIds: number[],
    sourceLabel?: string,
    addTags: string[] = []
  ) =>
    isTauriEnv()
      ? invoke<number>("batch_update_metadata", {
          fileIds,
          sourceLabel: sourceLabel ?? null,
          addTags,
        })
      : Promise.resolve(fileIds.length),
  getFilePreview: (fileId: number) =>
    isTauriEnv()
      ? invoke<FilePreviewData>("get_file_preview", { fileId })
      : demoMock.getFilePreview(fileId),
  previewArchive: (overdueDays?: number, accountFilter?: string) =>
    isTauriEnv()
      ? invoke<ArchivePreview>("preview_archive", {
          overdueDays: overdueDays ?? null,
          accountFilter:
            accountFilter && accountFilter !== "all" ? accountFilter : null,
        })
      : demoMock.previewArchive(overdueDays),
  executeArchive: (
    overdueDays?: number,
    accountFilter?: string,
    selectedFileIds?: number[]
  ) =>
    isTauriEnv()
      ? invoke<ArchiveResult>("execute_archive", {
          overdueDays: overdueDays ?? null,
          accountFilter:
            accountFilter && accountFilter !== "all" ? accountFilter : null,
          selectedFileIds: selectedFileIds ?? null,
        })
      : Promise.resolve({
          batch_id: "demo-batch",
          moved_count: selectedFileIds?.length ?? 2,
          copied_count: 0,
          skipped_duplicate_count: 1,
          quarantined_duplicate_count: 0,
          failed_count: 0,
          cleaned_empty_dirs: 1,
          total_bytes_processed: 686_056_144,
          errors: [],
        }),
  listMigrationBatches: () =>
    isTauriEnv()
      ? invoke<MigrationBatch[]>("list_migration_batches")
      : demoMock.listMigrationBatches(),
  rollbackBatch: (batchId: string) =>
    isTauriEnv()
      ? invoke<RollbackResult>("rollback_batch", { batchId })
      : Promise.resolve({
          batch_id: batchId,
          restored_count: 2,
          failed_count: 0,
          errors: [],
        }),
  findDuplicates: (scope: string = "all") =>
    isTauriEnv()
      ? invoke<DedupSummary>("find_duplicates", { scope })
      : demoMock.findDuplicates(),
  cleanupDuplicates: (
    fileIds: number[],
    action: "hardlink" | "quarantine" | "trash"
  ) =>
    isTauriEnv()
      ? invoke<DedupActionResult>("cleanup_duplicates", { fileIds, action })
      : Promise.resolve({
          processed_count: fileIds.length,
          freed_bytes: 312_400_120,
          failed_count: 0,
          action,
          errors: [],
        }),
  listQuarantinedFiles: () =>
    isTauriEnv()
      ? invoke<FileRecord[]>("list_quarantined_files")
      : Promise.resolve([]),
  restoreQuarantined: (fileIds: number[]) =>
    isTauriEnv()
      ? invoke<QuarantineActionResult>("restore_quarantined", { fileIds })
      : Promise.resolve({
          processed_count: fileIds.length,
          bytes: 0,
          failed_count: 0,
          errors: [],
        }),
  purgeQuarantined: (fileIds: number[]) =>
    isTauriEnv()
      ? invoke<QuarantineActionResult>("purge_quarantined", { fileIds })
      : Promise.resolve({
          processed_count: fileIds.length,
          bytes: 0,
          failed_count: 0,
          errors: [],
        }),
  scanWechatCaches: () =>
    isTauriEnv()
      ? invoke<CacheFolderItem[]>("scan_wechat_caches")
      : demoMock.scanWechatCaches(),
  cleanWechatCaches: (paths: string[]) =>
    isTauriEnv()
      ? invoke<CacheCleanResult>("clean_wechat_caches", { paths })
      : Promise.resolve({
          cleaned_files: 1842,
          freed_bytes: 1_120_400_000,
          failed_count: 0,
          errors: [],
        }),
  exportCsv: (filter: SearchFilter, outputPath: string) =>
    isTauriEnv()
      ? invoke<number>("export_csv", { filter, outputPath })
      : Promise.resolve(6),
  openFile: (path: string) =>
    isTauriEnv() ? invoke<void>("open_file", { path }) : Promise.resolve(),
  revealInExplorer: (path: string) =>
    isTauriEnv()
      ? invoke<void>("reveal_in_explorer", { path })
      : Promise.resolve(),
  pickDirectory: async (title: string): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === "string" ? selected : null;
  },
  pickSaveCsvPath: async (): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    const selected = await saveDialog({
      title: "导出文件清单 (CSV)",
      defaultPath: "WeVault_文件清单.csv",
      filters: [{ name: "CSV 表格", extensions: ["csv"] }],
    });
    return typeof selected === "string" ? selected : null;
  },
  onProgress: (cb: (progress: TaskProgress) => void): Promise<UnlistenFn> =>
    listen<TaskProgress>("wevault://progress", (event) => cb(event.payload)),
  onTrayAction: (cb: (action: string) => void): Promise<UnlistenFn> =>
    listen<string>("wevault://tray-action", (event) => cb(event.payload)),
  onAutoArchiveCompleted: (
    cb: (res: ArchiveResult) => void
  ): Promise<UnlistenFn> =>
    listen<ArchiveResult>("wevault://auto-archive-completed", (event) =>
      cb(event.payload)
    ),
  onLiveIndexed: (cb: (fileName: string) => void): Promise<UnlistenFn> =>
    listen<string>("wevault://live-indexed", (event) => cb(event.payload)),
};
