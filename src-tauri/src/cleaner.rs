use crate::detector::{detect_wechat_storage, normalize_windows_path};
use crate::models::{AppSettings, CacheCleanResult, CacheFolderItem};
use std::path::Path;
use walkdir::WalkDir;

/// Scans strictly safe, non-essential cache subdirectories inside detected WeChat / WeCom accounts.
/// NEVER touches chat databases (`db_storage`, `Msg`), chat documents (`msg/file`), or chat images (`msg/attach`).
pub fn scan_safe_caches(settings: &AppSettings) -> Vec<CacheFolderItem> {
    let detection = detect_wechat_storage(&settings.wechat_roots, &settings.account_aliases);
    let mut items = Vec::new();

    for acc in detection.accounts {
        let root = Path::new(&acc.root_path);
        let candidates: Vec<(&str, std::path::PathBuf, &str)> = match acc.version.as_str() {
            "4.x" => vec![
                (
                    "临时运行缓存 (cache)",
                    root.join("cache"),
                    "微信 4.x 临时运行缓存与缩略缓存，清理不影响文字聊天记录与文件",
                ),
                (
                    "临时目录 (temp)",
                    root.join("temp"),
                    "下载中断残留或临时文件，可安全清理",
                ),
                (
                    "朋友圈缓存 (sns)",
                    root.join("FileStorage").join("Sns"),
                    "浏览朋友圈产生的缓存图片/视频，清理后可重新加载",
                ),
            ],
            "3.x" => vec![
                (
                    "通用缓存 (FileStorage\\Cache)",
                    root.join("FileStorage").join("Cache"),
                    "微信 3.x 缩略图与临时缓存，清理不影响文字聊天记录",
                ),
                (
                    "朋友圈缓存 (FileStorage\\Sns)",
                    root.join("FileStorage").join("Sns"),
                    "浏览朋友圈产生的图片/视频缓存，清理后可按需重下",
                ),
                (
                    "通用临时目录 (FileStorage\\General)",
                    root.join("FileStorage").join("General"),
                    "公众号/网页浏览缓存文件，可安全释放",
                ),
            ],
            "wecom" => vec![
                (
                    "企业微信临时缓存 (Cache\\Temp)",
                    root.join("Cache").join("Temp"),
                    "企业微信临时运行缓存，不影响聊天记录与已保存文件",
                ),
            ],
            _ => vec![],
        };

        for (label, dir, note) in candidates {
            if !dir.is_dir() {
                continue;
            }
            let (file_count, size_bytes) = measure_dir(&dir);
            if file_count == 0 && size_bytes == 0 {
                continue;
            }
            let norm = normalize_windows_path(&dir);
            items.push(CacheFolderItem {
                id: format!("{}:{}", acc.account_id, norm),
                account_name: acc.display_name.clone(),
                category_label: label.to_string(),
                path: norm,
                file_count,
                size_bytes,
                safety_note: note.to_string(),
            });
        }
    }

    items.sort_by_key(|i| std::cmp::Reverse(i.size_bytes));
    items
}

fn measure_dir(dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut size = 0u64;
    for entry in WalkDir::new(dir).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                count += 1;
                size += m.len();
            }
        }
    }
    (count, size)
}

/// Safely cleans files inside the selected cache folders by sending them to OS Recycle Bin.
/// Keeps the cache root folders themselves intact so WeChat never encounters missing-dir errors.
pub fn clean_safe_cache_paths(paths: &[String]) -> CacheCleanResult {
    let mut cleaned_files = 0usize;
    let mut freed_bytes = 0u64;
    let mut failed_count = 0usize;
    let mut errors = Vec::new();

    for p_str in paths {
        let dir = Path::new(p_str);
        if !dir.is_dir() {
            continue;
        }
        // Extra safety check: refuse any path containing `db_storage` or `msg\file`
        let lower = p_str.to_ascii_lowercase();
        if lower.contains("db_storage") || lower.contains("msg\\file") || lower.contains("msg/file") {
            errors.push(format!("安全拦截：拒绝清理核心目录 {}", p_str));
            failed_count += 1;
            continue;
        }

        for entry in WalkDir::new(dir).into_iter().filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            let file_path = entry.path();
            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
            match trash::delete(file_path) {
                Ok(()) => {
                    cleaned_files += 1;
                    freed_bytes += sz;
                }
                Err(e) => {
                    failed_count += 1;
                    if errors.len() < 8 {
                        errors.push(format!(
                            "文件可能正在被微信占用 {}: {}",
                            file_path.file_name().unwrap_or_default().to_string_lossy(),
                            e
                        ));
                    }
                }
            }
        }
    }

    CacheCleanResult {
        cleaned_files,
        freed_bytes,
        failed_count,
        errors,
    }
}
