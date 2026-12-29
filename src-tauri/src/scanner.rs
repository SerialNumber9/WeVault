use crate::db::{Database, UpsertFileInput};
use crate::detector::{detect_wechat_storage, normalize_windows_path};
use crate::extractor::extract_text_for_index;
use crate::models::{AppSettings, DetectedAccount, FileCategory, FileRule, ScanSummary, TaskProgress};
use crate::rules::evaluate_rules_for_file;
use crate::source_resolver::{FilesystemSourceResolver, SourceResolver};
use chrono::Utc;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Instant, UNIX_EPOCH};
use walkdir::WalkDir;

const QUICK_HASH_FULL_THRESHOLD: u64 = 256 * 1024; // <= 256 KB: single-pass full SHA-256
const SMALL_FULL_SHA_LIMIT: u64 = 32 * 1024 * 1024; // <= 32 MB: always compute full SHA-256
const MAX_CONTENT_INDEX_CHARS: usize = 24_000;

pub fn compute_sha256(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("无法打开文件 {}: {}", path.display(), e))?;
    let mut reader = BufReader::with_capacity(128 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("读取文件失败 {}: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

/// Fast stage-1 fingerprint:
/// - For files <= 256 KB, returns `(full_sha256, Some(full_sha256))` in a single read.
/// - For larger files, hashes `size || head 64KB || middle 64KB || tail 64KB` in <1ms.
pub fn compute_quick_hash(path: &Path, size: u64) -> Result<(String, Option<String>), String> {
    if size <= QUICK_HASH_FULL_THRESHOLD {
        let full = compute_sha256(path)?;
        return Ok((full.clone(), Some(full)));
    }

    let mut file = File::open(path).map_err(|e| format!("无法打开文件 {}: {}", path.display(), e))?;
    let mut hasher = Sha256::new();
    hasher.update(size.to_le_bytes());

    let chunk = 64 * 1024usize;
    let mut buf = vec![0u8; chunk];

    // Head
    let n = file.read(&mut buf).map_err(|e| e.to_string())?;
    hasher.update(&buf[..n]);

    // Middle
    if size > (chunk as u64) * 2 {
        let mid = (size / 2).saturating_sub((chunk / 2) as u64);
        file.seek(SeekFrom::Start(mid)).map_err(|e| e.to_string())?;
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
    }

    // Tail
    let tail = size.saturating_sub(chunk as u64);
    file.seek(SeekFrom::Start(tail)).map_err(|e| e.to_string())?;
    let n = file.read(&mut buf).map_err(|e| e.to_string())?;
    hasher.update(&buf[..n]);

    Ok((hex_encode(&hasher.finalize()), None))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn system_time_to_unix(st: std::io::Result<std::time::SystemTime>) -> i64 {
    st.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or_else(|| Utc::now().timestamp())
}

pub fn scan_and_index<F>(
    db: &Database,
    settings: &AppSettings,
    rules: &[FileRule],
    on_progress: F,
) -> Result<ScanSummary, String>
where
    F: Fn(TaskProgress) + Send + Sync,
{
    let detection = detect_wechat_storage(&settings.wechat_roots, &settings.account_aliases);
    scan_accounts_and_archive(db, settings, rules, &detection.accounts, on_progress)
}

pub fn scan_accounts_and_archive<F>(
    db: &Database,
    settings: &AppSettings,
    rules: &[FileRule],
    accounts: &[DetectedAccount],
    on_progress: F,
) -> Result<ScanSummary, String>
where
    F: Fn(TaskProgress) + Send + Sync,
{
    let start = Instant::now();
    let scan_ts = Utc::now().timestamp();
    let resolver = FilesystemSourceResolver;

    let mut scanned_wechat_files = 0usize;
    let mut scanned_archived_files = 0usize;
    let mut newly_indexed = 0usize;
    let mut updated = 0usize;
    let mut newly_created_ids: Vec<i64> = Vec::new();

    on_progress(TaskProgress {
        task: "scan".into(),
        phase: "正在遍历微信与归档目录...".into(),
        current: 0,
        total: 0,
        detail: "建立文件目录索引".into(),
        percent: 5,
    });

    // 1. Scan detected WeChat accounts (safe whitelist: msg/file and optional msg/video)
    for account in accounts {
        let alias = settings.account_aliases.get(&account.account_id).map(|s| s.as_str());

        if let Some(ref file_dir) = account.file_dir {
            let dir_path = Path::new(file_dir);
            if dir_path.is_dir() {
                for entry in WalkDir::new(dir_path).into_iter().filter_map(Result::ok) {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let path = entry.path();
                    if should_skip_system_file(path) {
                        continue;
                    }
                    if let Some(input) = build_upsert_input(
                        path,
                        "wechat",
                        &account.account_id,
                        "chat_file",
                        alias,
                        &resolver,
                    ) {
                        let (id, is_new, _) = db.upsert_scanned_file(&input, scan_ts)?;
                        scanned_wechat_files += 1;
                        if is_new {
                            newly_indexed += 1;
                            newly_created_ids.push(id);
                        } else {
                            updated += 1;
                        }
                    }
                }
            }
        }

        if settings.include_videos {
            if let Some(ref video_dir) = account.video_dir {
                let dir_path = Path::new(video_dir);
                if dir_path.is_dir() {
                    for entry in WalkDir::new(dir_path).into_iter().filter_map(Result::ok) {
                        if !entry.file_type().is_file() {
                            continue;
                        }
                        let path = entry.path();
                        if should_skip_system_file(path) {
                            continue;
                        }
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if FileCategory::from_extension(ext) != FileCategory::Video {
                            continue;
                        }
                        if let Some(input) = build_upsert_input(
                            path,
                            "wechat",
                            &account.account_id,
                            "chat_video",
                            alias,
                            &resolver,
                        ) {
                            let (id, is_new, _) = db.upsert_scanned_file(&input, scan_ts)?;
                            scanned_wechat_files += 1;
                            if is_new {
                                newly_indexed += 1;
                                newly_created_ids.push(id);
                            } else {
                                updated += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Scan Archive Vault directory
    let archive_path = Path::new(&settings.archive_root);
    let quarantine_norm =
        normalize_windows_path(Path::new(&settings.quarantine_root)).to_ascii_lowercase();
    if !settings.archive_root.trim().is_empty() && archive_path.is_dir() {
        for entry in WalkDir::new(archive_path).into_iter().filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if should_skip_system_file(path) {
                continue;
            }
            let norm_lower = normalize_windows_path(path).to_ascii_lowercase();
            if !quarantine_norm.is_empty() && norm_lower.starts_with(&quarantine_norm) {
                continue;
            }
            if let Some(input) =
                build_upsert_input(path, "archived", "archive", "archive", None, &resolver)
            {
                let (id, is_new, _) = db.upsert_scanned_file(&input, scan_ts)?;
                scanned_archived_files += 1;
                if is_new {
                    newly_indexed += 1;
                    newly_created_ids.push(id);
                } else {
                    updated += 1;
                }
            }
        }
    }

    // 3. Remove files that no longer exist on disk from active statuses
    let removed_missing = db.remove_unseen_in_statuses(&["wechat", "archived"], scan_ts)?;

    // 4a. Stage-1 quick hash (single-pass full SHA-256 for small files <=256KB)
    let need_quick = db.list_files_needing_quick_hash()?;
    let quick_total = need_quick.len();
    let quick_done = AtomicUsize::new(0);
    if quick_total > 0 {
        on_progress(TaskProgress {
            task: "scan".into(),
            phase: "计算文件快速指纹...".into(),
            current: 0,
            total: quick_total,
            detail: format!("共 {} 个待校验文件", quick_total),
            percent: 25,
        });
    }

    let quick_results: Vec<(String, String, Option<String>)> = need_quick
        .par_iter()
        .filter_map(|(path_str, size)| {
            let res = compute_quick_hash(Path::new(path_str), *size)
                .ok()
                .map(|(q, full)| (path_str.clone(), q, full));
            let done = quick_done.fetch_add(1, Ordering::Relaxed) + 1;
            if done == quick_total || done.is_multiple_of(100) {
                let pct = 25 + ((done * 25) / quick_total.max(1)).min(25);
                on_progress(TaskProgress {
                    task: "scan".into(),
                    phase: "计算文件快速指纹...".into(),
                    current: done,
                    total: quick_total,
                    detail: format!("{}/{}", done, quick_total),
                    percent: pct as u8,
                });
            }
            res
        })
        .collect();

    let mut hashed_files = 0usize;
    for (path_str, qhash, maybe_full) in quick_results {
        if maybe_full.is_some() {
            hashed_files += 1;
        }
        let _ = db.update_file_hashes(&path_str, Some(&qhash), maybe_full.as_deref());
    }

    // 4b. Stage-2 exact SHA-256 for <=32MB files AND any large file whose quick_hash collided
    let need_full = db.list_files_needing_full_sha256(SMALL_FULL_SHA_LIMIT)?;
    let full_total = need_full.len();
    let full_done = AtomicUsize::new(0);
    if full_total > 0 {
        on_progress(TaskProgress {
            task: "scan".into(),
            phase: "计算精确 SHA-256 哈希...".into(),
            current: 0,
            total: full_total,
            detail: format!("共 {} 个文件", full_total),
            percent: 50,
        });
    }

    let full_results: Vec<(String, String)> = need_full
        .par_iter()
        .filter_map(|(path_str, _size)| {
            let res = compute_sha256(Path::new(path_str))
                .ok()
                .map(|h| (path_str.clone(), h));
            let done = full_done.fetch_add(1, Ordering::Relaxed) + 1;
            if done == full_total || done.is_multiple_of(40) {
                let pct = 50 + ((done * 25) / full_total.max(1)).min(25);
                on_progress(TaskProgress {
                    task: "scan".into(),
                    phase: "计算精确 SHA-256 哈希...".into(),
                    current: done,
                    total: full_total,
                    detail: format!("{}/{}", done, full_total),
                    percent: pct as u8,
                });
            }
            res
        })
        .collect();

    hashed_files += full_results.len();
    for (path_str, hash) in full_results {
        let _ = db.update_file_hash(&path_str, &hash);
    }

    // 5. Full-text content extraction for FTS5 search
    let mut content_indexed = 0usize;
    if settings.enable_content_index {
        let need_content = db.list_files_needing_content_index()?;
        let c_total = need_content.len();
        let c_done = AtomicUsize::new(0);
        if c_total > 0 {
            on_progress(TaskProgress {
                task: "scan".into(),
                phase: "建立文档正文全文索引...".into(),
                current: 0,
                total: c_total,
                detail: format!("正在解析 {} 个文档（PDF/Office/TXT）", c_total),
                percent: 76,
            });
        }

        let extracted: Vec<(i64, Option<String>)> = need_content
            .par_iter()
            .map(|(id, path_str, ext, _size)| {
                let text = extract_text_for_index(Path::new(path_str), ext, MAX_CONTENT_INDEX_CHARS);
                let done = c_done.fetch_add(1, Ordering::Relaxed) + 1;
                if done == c_total || done.is_multiple_of(20) {
                    let pct = 76 + ((done * 18) / c_total.max(1)).min(18);
                    on_progress(TaskProgress {
                        task: "scan".into(),
                        phase: "建立文档正文全文索引...".into(),
                        current: done,
                        total: c_total,
                        detail: format!("{}/{}", done, c_total),
                        percent: pct as u8,
                    });
                }
                (*id, text)
            })
            .collect();

        for (id, text) in extracted {
            if text.is_some() {
                content_indexed += 1;
            }
            let _ = db.update_file_content(id, text.as_deref());
        }
    }

    // 6. Auto-apply enabled rules to newly indexed files
    let mut rules_applied = 0usize;
    if !rules.is_empty() && !newly_created_ids.is_empty() {
        for fid in newly_created_ids {
            if let Ok(Some(rec)) = db.get_file_by_id(fid) {
                if let Some((new_label, new_tags)) = evaluate_rules_for_file(&rec, rules) {
                    if db.update_file_metadata(fid, new_label, Some(new_tags)).is_ok() {
                        rules_applied += 1;
                    }
                }
            }
        }
    }

    db.set_last_scan_at(scan_ts)?;

    on_progress(TaskProgress {
        task: "scan".into(),
        phase: "扫描完成".into(),
        current: scanned_wechat_files + scanned_archived_files,
        total: scanned_wechat_files + scanned_archived_files,
        detail: "索引已更新".into(),
        percent: 100,
    });

    Ok(ScanSummary {
        scanned_wechat_files,
        scanned_archived_files,
        newly_indexed,
        updated,
        removed_missing,
        hashed_files,
        content_indexed,
        rules_applied,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

fn should_skip_system_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.is_empty()
        || name.starts_with("~$")
        || name.ends_with(".wevault.tmp")
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case("thumbs.db")
        || name == ".DS_Store"
        || name == "wevault_manifest.json"
}

fn build_upsert_input(
    path: &Path,
    location_status: &str,
    account_id: &str,
    channel: &str,
    alias: Option<&str>,
    resolver: &dyn SourceResolver,
) -> Option<UpsertFileInput> {
    let meta = std::fs::metadata(path).ok()?;
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let category = FileCategory::from_extension(&extension).as_key().to_string();
    let modified_at = system_time_to_unix(meta.modified());
    let created_at = system_time_to_unix(meta.created());
    let normalized_path = normalize_windows_path(path);

    let resolved = resolver.resolve(path, account_id, channel, alias);

    Some(UpsertFileInput {
        current_path: normalized_path.clone(),
        original_path: normalized_path,
        file_name,
        extension,
        category,
        size_bytes: meta.len(),
        modified_at,
        created_at,
        location_status: location_status.to_string(),
        source_account: resolved.source_account,
        source_channel: resolved.source_channel,
        source_label: resolved.source_label,
        source_contact: resolved.source_contact,
        source_chat_name: resolved.source_chat_name,
        source_chat_type: resolved.source_chat_type,
    })
}
