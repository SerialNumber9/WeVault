use crate::archiver::{resolve_unique_path, safe_move_file};
use crate::db::Database;
use crate::detector::normalize_windows_path;
use crate::models::QuarantineActionResult;
use std::path::{Path, PathBuf};

/// Restores selected quarantined files back to their original paths.
pub fn restore_quarantined_files(
    db: &Database,
    file_ids: &[i64],
) -> Result<QuarantineActionResult, String> {
    let mut processed_count = 0usize;
    let mut bytes = 0u64;
    let mut failed_count = 0usize;
    let mut errors = Vec::new();

    for &fid in file_ids {
        let Some(rec) = db.get_file_by_id(fid)? else {
            continue;
        };
        if rec.location_status != "quarantined" {
            continue;
        }
        let src = Path::new(&rec.current_path);
        if !src.exists() {
            let _ = db.delete_file_record(fid);
            errors.push(format!("隔离区文件已不存在: {}", rec.file_name));
            failed_count += 1;
            continue;
        }
        let target_raw = PathBuf::from(&rec.original_path);
        let target = if target_raw.exists() {
            resolve_unique_path(&target_raw)
        } else {
            target_raw
        };
        let target_str = normalize_windows_path(&target);
        match safe_move_file(src, &target, rec.sha256.as_deref()) {
            Ok(()) => {
                let restored_status = if rec.source_channel == "archive" {
                    "archived"
                } else {
                    "wechat"
                };
                db.mark_file_restored(fid, &target_str, restored_status)?;
                processed_count += 1;
                bytes += rec.size_bytes;
            }
            Err(e) => {
                errors.push(e);
                failed_count += 1;
            }
        }
    }

    Ok(QuarantineActionResult {
        processed_count,
        bytes,
        failed_count,
        errors,
    })
}

/// Moves selected quarantined files to the system Recycle Bin (safe final cleanup).
pub fn purge_quarantined_to_trash(
    db: &Database,
    file_ids: &[i64],
) -> Result<QuarantineActionResult, String> {
    let mut processed_count = 0usize;
    let mut bytes = 0u64;
    let mut failed_count = 0usize;
    let mut errors = Vec::new();

    for &fid in file_ids {
        let Some(rec) = db.get_file_by_id(fid)? else {
            continue;
        };
        if rec.location_status != "quarantined" {
            continue;
        }
        let src = Path::new(&rec.current_path);
        if !src.exists() {
            let _ = db.delete_file_record(fid);
            processed_count += 1;
            continue;
        }
        match trash::delete(src) {
            Ok(()) => {
                db.delete_file_record(fid)?;
                processed_count += 1;
                bytes += rec.size_bytes;
            }
            Err(e) => {
                errors.push(format!("移入回收站失败 {}: {}", rec.file_name, e));
                failed_count += 1;
            }
        }
    }

    Ok(QuarantineActionResult {
        processed_count,
        bytes,
        failed_count,
        errors,
    })
}
