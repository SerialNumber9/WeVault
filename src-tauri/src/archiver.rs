use crate::db::Database;
use crate::detector::normalize_windows_path;
use crate::models::{
    AppSettings, ArchivePreview, ArchivePreviewItem, ArchiveResult, FileCategory, MigrationBatch,
    RollbackResult, TaskProgress,
};
use crate::scanner::compute_sha256;
use chrono::{Local, TimeZone, Utc};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Sanitizes a single path segment for Windows/macOS filesystems.
fn sanitize_folder_segment(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim_matches([' ', '.']).to_string();
    if trimmed.is_empty() {
        "未分类".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Computes destination archive path according to the configured template:
/// - `category_month` (default): `<root>/<类型>/<YYYY-MM>/<file>`
/// - `month_category`: `<root>/<YYYY-MM>/<类型>/<file>`
/// - `account_category_month`: `<root>/<账号>/<类型>/<YYYY-MM>/<file>`
/// - `source_month`: `<root>/<来源>/<YYYY-MM>/<file>`
/// - `month_only`: `<root>/<YYYY-MM>/<file>`
pub fn build_archive_destination_with_template(
    archive_root: &Path,
    template: &str,
    category_key: &str,
    modified_at: i64,
    account_name: &str,
    source_label: &str,
    file_name: &str,
) -> PathBuf {
    let cat_folder = FileCategory::folder_name_from_key(category_key);
    let ym = Local
        .timestamp_opt(modified_at, 0)
        .single()
        .map(|dt| dt.format("%Y-%m").to_string())
        .unwrap_or_else(|| {
            Utc.timestamp_opt(modified_at, 0)
                .single()
                .map(|dt| dt.format("%Y-%m").to_string())
                .unwrap_or_else(|| "unknown".to_string())
        });

    match template {
        "month_category" => archive_root.join(ym).join(cat_folder).join(file_name),
        "account_category_month" => archive_root
            .join(sanitize_folder_segment(account_name))
            .join(cat_folder)
            .join(ym)
            .join(file_name),
        "source_month" => archive_root
            .join(sanitize_folder_segment(source_label))
            .join(ym)
            .join(file_name),
        "month_only" => archive_root.join(ym).join(file_name),
        _ => archive_root.join(cat_folder).join(ym).join(file_name),
    }
}

/// Convenience helper for default `Category / YYYY-MM / filename` layout.
pub fn build_archive_destination(
    archive_root: &Path,
    category_key: &str,
    modified_at: i64,
    file_name: &str,
) -> PathBuf {
    build_archive_destination_with_template(
        archive_root,
        "category_month",
        category_key,
        modified_at,
        "",
        "",
        file_name,
    )
}

/// Ensures we never overwrite an existing file at `dst` by appending ` (1)`, ` (2)`, etc.
pub fn resolve_unique_path(dst: &Path) -> PathBuf {
    if !dst.exists() {
        return dst.to_path_buf();
    }
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    let stem = dst.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = dst.extension().and_then(|e| e.to_str());

    for idx in 1..10_000 {
        let candidate_name = match ext {
            Some(e) if !e.is_empty() => format!("{} ({}).{}", stem, idx, e),
            _ => format!("{} ({})", stem, idx),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }

    let fallback_name = format!(
        "{}_{}",
        stem,
        Uuid::new_v4().to_string().chars().take(8).collect::<String>()
    );
    match ext {
        Some(e) if !e.is_empty() => parent.join(format!("{}.{}", fallback_name, e)),
        _ => parent.join(fallback_name),
    }
}

/// Safely moves a file across drives if necessary:
/// 1. Attempts fast atomic `fs::rename`.
/// 2. Falls back to copying to a temporary file, verifying size & SHA-256,
///    renaming into place, and only then deleting the source.
pub fn safe_move_file(src: &Path, dst: &Path, expected_sha256: Option<&str>) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目标目录失败 {}: {}", parent.display(), e))?;
    }

    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    let tmp_name = format!(
        "{}.{}.wevault.tmp",
        dst.file_name().unwrap_or_default().to_string_lossy(),
        Uuid::new_v4().to_string().chars().take(6).collect::<String>()
    );
    let tmp_path = dst.with_file_name(tmp_name);

    let src_len = fs::metadata(src)
        .map_err(|e| format!("读取源文件信息失败 {}: {}", src.display(), e))?
        .len();

    let copied = fs::copy(src, &tmp_path).map_err(|e| {
        format!(
            "跨盘复制文件失败 {} -> {}: {}",
            src.display(),
            tmp_path.display(),
            e
        )
    })?;

    if copied != src_len {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "文件复制校验失败（大小不一致: {} != {}）",
            copied, src_len
        ));
    }

    if let Some(expected) = expected_sha256 {
        let actual = compute_sha256(&tmp_path)?;
        if actual != expected {
            let _ = fs::remove_file(&tmp_path);
            return Err("文件跨盘复制后 SHA-256 校验不一致，已中止移动以保护原文件".to_string());
        }
    }

    if let Err(e) = fs::rename(&tmp_path, dst) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("落盘目标文件失败 {}: {}", dst.display(), e));
    }

    fs::remove_file(src).map_err(|e| {
        format!(
            "目标已写入但删除微信源文件失败（可能正在被占用）{}: {}",
            src.display(),
            e
        )
    })?;

    Ok(())
}

/// Safely removes empty leaf date directories inside WeChat's `file` / `video` subdirectories.
/// Never removes `file`, `video`, `msg`, `FileStorage`, or account root directories.
pub fn cleanup_empty_parent_dirs(moved_src_paths: &[PathBuf]) -> usize {
    let protected_names: HashSet<&str> = [
        "file",
        "video",
        "msg",
        "filestorage",
        "xwechat_files",
        "wechat files",
    ]
    .into_iter()
    .collect();

    let mut dirs_to_check: Vec<PathBuf> = moved_src_paths
        .iter()
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .collect();
    // Sort deepest paths first
    dirs_to_check.sort_by_key(|a| std::cmp::Reverse(a.components().count()));
    dirs_to_check.dedup();

    let mut removed = 0usize;
    let mut visited: HashSet<PathBuf> = HashSet::new();
    for start_dir in dirs_to_check {
        let mut current = Some(start_dir);
        while let Some(dir) = current {
            if !visited.insert(dir.clone()) {
                break;
            }
            let name_lower = dir
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if protected_names.contains(name_lower.as_str()) {
                break;
            }
            let is_empty = fs::read_dir(&dir)
                .map(|mut it| it.next().is_none())
                .unwrap_or(false);
            if is_empty && fs::remove_dir(&dir).is_ok() {
                removed += 1;
                current = dir.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }
    removed
}

pub fn preview_overdue_archive(
    db: &Database,
    settings: &AppSettings,
    overdue_days_override: Option<u32>,
    account_filter: Option<&str>,
) -> Result<ArchivePreview, String> {
    let overdue_days = overdue_days_override.unwrap_or(settings.overdue_days);
    let cutoff_ts = Utc::now().timestamp() - (overdue_days as i64) * 86400;
    let target_root = PathBuf::from(&settings.archive_root);

    let candidates =
        db.list_overdue_wechat_files(cutoff_ts, settings.include_videos, account_filter)?;

    let mut items = Vec::with_capacity(candidates.len());
    let mut total_size = 0u64;
    let mut duplicate_count = 0usize;
    let mut duplicate_size = 0u64;
    let mut seen_hashes_in_preview: HashMap<String, String> = HashMap::new();

    for file in candidates {
        let src = Path::new(&file.current_path);
        if !src.exists() {
            continue;
        }

        let sha = match file.sha256 {
            Some(ref s) => Some(s.clone()),
            None => {
                if let Ok(h) = compute_sha256(src) {
                    let _ = db.update_file_hash(&file.current_path, &h);
                    Some(h)
                } else {
                    None
                }
            }
        };

        let acc_display = settings
            .account_aliases
            .get(&file.source_account)
            .filter(|s| !s.trim().is_empty())
            .map(String::as_str)
            .unwrap_or(&file.source_account);
        let dst_raw = build_archive_destination_with_template(
            &target_root,
            &settings.archive_template,
            &file.category,
            file.modified_at,
            acc_display,
            &file.source_label,
            &file.file_name,
        );
        let dst_str = normalize_windows_path(&dst_raw);

        let existing_archive_path = if let Some(ref h) = sha {
            if let Some(p) = db.find_archived_by_sha256(h)? {
                Some(p)
            } else if let Some(p) = seen_hashes_in_preview.get(h) {
                Some(p.clone())
            } else {
                seen_hashes_in_preview.insert(h.clone(), dst_str.clone());
                None
            }
        } else {
            None
        };

        let is_dup = existing_archive_path.is_some();
        if is_dup {
            duplicate_count += 1;
            duplicate_size += file.size_bytes;
        }
        total_size += file.size_bytes;

        items.push(ArchivePreviewItem {
            file_id: file.id,
            file_name: file.file_name,
            category: file.category,
            size_bytes: file.size_bytes,
            modified_at: file.modified_at,
            source_label: file.source_label,
            src_path: file.current_path,
            dst_path: dst_str,
            is_duplicate_in_archive: is_dup,
            existing_archive_path,
        });
    }

    Ok(ArchivePreview {
        overdue_days,
        target_root: settings.archive_root.clone(),
        move_mode: settings.move_mode.clone(),
        duplicate_strategy: settings.duplicate_strategy.clone(),
        total_candidates: items.len(),
        total_size,
        duplicate_count,
        duplicate_size,
        items,
    })
}

pub fn execute_archive<F>(
    db: &Database,
    settings: &AppSettings,
    overdue_days_override: Option<u32>,
    account_filter: Option<&str>,
    selected_file_ids: Option<Vec<i64>>,
    trigger_source: &str,
    on_progress: F,
) -> Result<ArchiveResult, String>
where
    F: Fn(TaskProgress) + Send + Sync,
{
    if settings.archive_root.trim().is_empty() {
        return Err("请先在设置中指定目标归档目录".to_string());
    }

    let overdue_days = overdue_days_override.unwrap_or(settings.overdue_days);
    let cutoff_ts = Utc::now().timestamp() - (overdue_days as i64) * 86400;
    let target_root = PathBuf::from(&settings.archive_root);
    fs::create_dir_all(&target_root)
        .map_err(|e| format!("无法创建目标归档目录 {}: {}", target_root.display(), e))?;

    let mut candidates = if let Some(ref ids) = selected_file_ids {
        let mut selected = Vec::new();
        for &id in ids {
            if let Some(rec) = db.get_file_by_id(id)? {
                if rec.location_status == "wechat" {
                    selected.push(rec);
                }
            }
        }
        selected
    } else {
        db.list_overdue_wechat_files(cutoff_ts, settings.include_videos, account_filter)?
    };

    let mut seen_ids = HashSet::new();
    candidates.retain(|c| seen_ids.insert(c.id));

    let total_count = candidates.len();
    if total_count == 0 {
        return Ok(ArchiveResult {
            batch_id: String::new(),
            moved_count: 0,
            copied_count: 0,
            skipped_duplicate_count: 0,
            quarantined_duplicate_count: 0,
            failed_count: 0,
            cleaned_empty_dirs: 0,
            total_bytes_processed: 0,
            errors: Vec::new(),
        });
    }

    let batch_id = Uuid::new_v4().to_string();
    let now = Utc::now().timestamp();
    let mut batch = MigrationBatch {
        batch_id: batch_id.clone(),
        created_at: now,
        mode: settings.move_mode.clone(),
        trigger_source: trigger_source.to_string(),
        overdue_days,
        target_root: settings.archive_root.clone(),
        moved_count: 0,
        skipped_duplicate_count: 0,
        failed_count: 0,
        total_bytes: 0,
        status: "completed".to_string(),
    };
    db.create_migration_batch(&batch)?;

    let mut moved_count = 0usize;
    let mut copied_count = 0usize;
    let mut skipped_duplicate_count = 0usize;
    let mut quarantined_duplicate_count = 0usize;
    let mut failed_count = 0usize;
    let mut total_bytes_processed = 0u64;
    let mut moved_src_paths: Vec<PathBuf> = Vec::new();
    let mut errors = Vec::new();

    for (idx, mut file) in candidates.into_iter().enumerate() {
        let pct = (((idx + 1) * 100) / total_count.max(1)).min(99) as u8;
        if idx == 0 || (idx + 1) % 5 == 0 || idx + 1 == total_count {
            on_progress(TaskProgress {
                task: "archive".into(),
                phase: "正在归档微信文件...".into(),
                current: idx + 1,
                total: total_count,
                detail: file.file_name.clone(),
                percent: pct,
            });
        }

        let src = PathBuf::from(&file.current_path);
        if !src.exists() {
            let msg = format!("源文件不存在: {}", file.current_path);
            let _ = db.record_migration_item(
                &batch_id,
                Some(file.id),
                &file.current_path,
                "",
                file.size_bytes,
                file.sha256.as_deref(),
                "failed",
                "failed",
                Some(&msg),
            );
            errors.push(msg);
            failed_count += 1;
            continue;
        }

        if file.sha256.is_none() {
            match compute_sha256(&src) {
                Ok(h) => {
                    let _ = db.update_file_hash(&file.current_path, &h);
                    file.sha256 = Some(h);
                }
                Err(e) => {
                    let _ = db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        "",
                        file.size_bytes,
                        None,
                        "failed",
                        "failed",
                        Some(&e),
                    );
                    errors.push(e);
                    failed_count += 1;
                    continue;
                }
            }
        }

        let existing_dup = match file.sha256.as_deref() {
            Some(h) => db.find_archived_by_sha256(h)?,
            None => None,
        };

        if let Some(existing_path) = existing_dup {
            match settings.duplicate_strategy.as_str() {
                "skip_keep_source" => {
                    skipped_duplicate_count += 1;
                    let _ = db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &existing_path,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "skipped",
                        "done",
                        Some("归档库已存在相同内容文件，已跳过"),
                    );
                    continue;
                }
                "dedup_quarantine_source" => {
                    let q_dir = PathBuf::from(&settings.quarantine_root).join(&batch_id);
                    let q_dst = resolve_unique_path(&q_dir.join(&file.file_name));
                    let q_dst_str = normalize_windows_path(&q_dst);
                    match safe_move_file(&src, &q_dst, file.sha256.as_deref()) {
                        Ok(()) => {
                            moved_src_paths.push(src);
                            db.mark_file_quarantined(file.id, &q_dst_str)?;
                            db.record_migration_item(
                                &batch_id,
                                Some(file.id),
                                &file.current_path,
                                &q_dst_str,
                                file.size_bytes,
                                file.sha256.as_deref(),
                                "dedup_quarantined",
                                "done",
                                Some(&format!("归档库已有副本: {}", existing_path)),
                            )?;
                            quarantined_duplicate_count += 1;
                            total_bytes_processed += file.size_bytes;
                        }
                        Err(e) => {
                            let _ = db.record_migration_item(
                                &batch_id,
                                Some(file.id),
                                &file.current_path,
                                &q_dst_str,
                                file.size_bytes,
                                file.sha256.as_deref(),
                                "dedup_quarantined",
                                "failed",
                                Some(&e),
                            );
                            errors.push(e);
                            failed_count += 1;
                        }
                    }
                    continue;
                }
                _ => {}
            }
        }

        let acc_display = settings
            .account_aliases
            .get(&file.source_account)
            .filter(|s| !s.trim().is_empty())
            .map(String::as_str)
            .unwrap_or(&file.source_account);
        let dst_raw = build_archive_destination_with_template(
            &target_root,
            &settings.archive_template,
            &file.category,
            file.modified_at,
            acc_display,
            &file.source_label,
            &file.file_name,
        );
        let dst = resolve_unique_path(&dst_raw);
        let dst_str = normalize_windows_path(&dst);

        if settings.move_mode == "copy" {
            if let Some(parent) = dst.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    let msg = format!("创建目录失败: {}", e);
                    errors.push(msg.clone());
                    failed_count += 1;
                    let _ = db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &dst_str,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "copied",
                        "failed",
                        Some(&msg),
                    );
                    continue;
                }
            }
            match fs::copy(&src, &dst) {
                Ok(_) => {
                    db.insert_archived_copy_record(&file, &dst_str, &batch_id, now)?;
                    db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &dst_str,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "copied",
                        "done",
                        None,
                    )?;
                    copied_count += 1;
                    total_bytes_processed += file.size_bytes;
                }
                Err(e) => {
                    let msg = format!("复制文件失败 {}: {}", file.file_name, e);
                    errors.push(msg.clone());
                    failed_count += 1;
                    let _ = db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &dst_str,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "copied",
                        "failed",
                        Some(&msg),
                    );
                }
            }
        } else {
            match safe_move_file(&src, &dst, file.sha256.as_deref()) {
                Ok(()) => {
                    moved_src_paths.push(src);
                    db.mark_file_moved_to_archive(file.id, &dst_str, &batch_id, now)?;
                    db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &dst_str,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "moved",
                        "done",
                        None,
                    )?;
                    moved_count += 1;
                    total_bytes_processed += file.size_bytes;
                }
                Err(e) => {
                    errors.push(e.clone());
                    failed_count += 1;
                    let _ = db.record_migration_item(
                        &batch_id,
                        Some(file.id),
                        &file.current_path,
                        &dst_str,
                        file.size_bytes,
                        file.sha256.as_deref(),
                        "moved",
                        "failed",
                        Some(&e),
                    );
                }
            }
        }
    }

    let cleaned_empty_dirs = if settings.clean_empty_dirs && !moved_src_paths.is_empty() {
        cleanup_empty_parent_dirs(&moved_src_paths)
    } else {
        0
    };

    batch.moved_count = moved_count + copied_count + quarantined_duplicate_count;
    batch.skipped_duplicate_count = skipped_duplicate_count;
    batch.failed_count = failed_count;
    batch.total_bytes = total_bytes_processed;
    batch.status = if failed_count > 0 && batch.moved_count > 0 {
        "partial".to_string()
    } else if failed_count > 0 && batch.moved_count == 0 {
        "failed".to_string()
    } else {
        "completed".to_string()
    };
    db.update_migration_batch_summary(&batch)?;

    // Keep archive vault self-describing with a lightweight manifest
    let _ = write_vault_manifest(db, &target_root);

    on_progress(TaskProgress {
        task: "archive".into(),
        phase: "归档完成".into(),
        current: total_count,
        total: total_count,
        detail: format!("成功处理 {} 个文件", batch.moved_count),
        percent: 100,
    });

    Ok(ArchiveResult {
        batch_id,
        moved_count,
        copied_count,
        skipped_duplicate_count,
        quarantined_duplicate_count,
        failed_count,
        cleaned_empty_dirs,
        total_bytes_processed,
        errors,
    })
}

/// Writes `wevault_manifest.json` in the archive root so archived metadata (original path,
/// source label, tags, SHA-256) remains portable even without WeVault installed.
pub fn write_vault_manifest(db: &Database, archive_root: &Path) -> Result<String, String> {
    if !archive_root.is_dir() {
        return Err("归档目录不存在".to_string());
    }
    let res = db.search_files(&crate::models::SearchFilter {
        location_status: Some("archived".to_string()),
        limit: Some(10000),
        ..Default::default()
    })?;
    let payload = serde_json::json!({
        "generated_at": Utc::now().to_rfc3339(),
        "total_archived": res.total,
        "total_bytes": res.total_size,
        "files": res.items.iter().map(|f| serde_json::json!({
            "file_name": f.file_name,
            "current_path": f.current_path,
            "original_path": f.original_path,
            "category": f.category,
            "size_bytes": f.size_bytes,
            "sha256": f.sha256,
            "modified_at": f.modified_at,
            "source_account": f.source_account,
            "source_label": f.source_label,
            "tags": f.tags,
            "archived_at": f.archived_at,
        })).collect::<Vec<_>>()
    });
    let manifest_path = archive_root.join("wevault_manifest.json");
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, text).map_err(|e| format!("写入归档清单失败: {}", e))?;
    Ok(normalize_windows_path(&manifest_path))
}

/// Exports a UTF-8 BOM CSV file listing the given search results for Excel.
pub fn export_files_csv(db: &Database, filter: &crate::models::SearchFilter, output_path: &Path) -> Result<usize, String> {
    let mut full_filter = filter.clone();
    full_filter.limit = Some(10000);
    full_filter.offset = Some(0);
    let res = db.search_files(&full_filter)?;

    let mut csv = String::from("\u{FEFF}文件名,类型,状态,来源,标签,大小(字节),修改时间,当前路径,原始路径,SHA256\r\n");
    for f in &res.items {
        let dt = Local
            .timestamp_opt(f.modified_at, 0)
            .single()
            .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        let cat = FileCategory::label_from_key(&f.category);
        let tags = f.tags.join(";");
        let row = [
            csv_escape(&f.file_name),
            csv_escape(cat),
            csv_escape(&f.location_status),
            csv_escape(&f.source_label),
            csv_escape(&tags),
            f.size_bytes.to_string(),
            csv_escape(&dt),
            csv_escape(&f.current_path),
            csv_escape(&f.original_path),
            csv_escape(f.sha256.as_deref().unwrap_or("")),
        ]
        .join(",");
        csv.push_str(&row);
        csv.push_str("\r\n");
    }

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(output_path, csv).map_err(|e| format!("导出 CSV 失败: {}", e))?;
    Ok(res.items.len())
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn rollback_batch(db: &Database, batch_id: &str) -> Result<RollbackResult, String> {
    let items = db.list_batch_items(batch_id)?;
    let mut restored_count = 0usize;
    let mut failed_count = 0usize;
    let mut errors = Vec::new();

    for item in items {
        if item.status != "done" {
            continue;
        }
        match item.action.as_str() {
            "moved" | "dedup_quarantined" => {
                let dst = PathBuf::from(&item.dst_path);
                let src = PathBuf::from(&item.src_path);
                if !dst.exists() {
                    errors.push(format!("归档文件已不存在，无法回滚: {}", item.dst_path));
                    failed_count += 1;
                    continue;
                }
                let restore_target = if src.exists() {
                    resolve_unique_path(&src)
                } else {
                    src
                };
                match safe_move_file(&dst, &restore_target, None) {
                    Ok(()) => {
                        if let Some(fid) = item.file_id {
                            let _ = db.mark_file_restored_to_wechat(
                                fid,
                                &normalize_windows_path(&restore_target),
                            );
                        }
                        let _ = db.update_migration_item_status(item.id, "rolled_back");
                        restored_count += 1;
                    }
                    Err(e) => {
                        errors.push(e);
                        failed_count += 1;
                    }
                }
            }
            "copied" => {
                let dst = PathBuf::from(&item.dst_path);
                if dst.exists() {
                    match fs::remove_file(&dst) {
                        Ok(()) => {
                            let _ = db.update_migration_item_status(item.id, "rolled_back");
                            restored_count += 1;
                        }
                        Err(e) => {
                            errors.push(format!("删除复制副本失败 {}: {}", item.dst_path, e));
                            failed_count += 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let new_status = if failed_count == 0 {
        "rolled_back"
    } else {
        "partial"
    };
    db.mark_batch_rolled_back(batch_id, new_status)?;

    Ok(RollbackResult {
        batch_id: batch_id.to_string(),
        restored_count,
        failed_count,
        errors,
    })
}
