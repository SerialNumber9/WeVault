use crate::models::{DetectedAccount, WeChatDetectionResult};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const IGNORED_SUBDIRS: &[&str] = &[
    "all users",
    "applet",
    "wmpf",
    "backup",
    "xwechat_cache",
    "cache",
    "temp",
    "log",
    "logs",
    "global",
    "upgrade",
];

/// Returns the true Windows "Documents" folder by checking Windows Registry
/// User Shell Folders first (handles users who moved Documents to D:\ etc.),
/// falling back to `dirs::document_dir()`.
pub fn get_documents_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders",
        ) {
            if let Ok(raw) = key.get_value::<String, _>("Personal") {
                let expanded = expand_windows_env_vars(&raw);
                let path = PathBuf::from(expanded);
                if path.exists() {
                    return Some(path);
                }
            }
        }
        if let Ok(key) =
            hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders")
        {
            if let Ok(raw) = key.get_value::<String, _>("Personal") {
                let path = PathBuf::from(raw);
                if path.exists() {
                    return Some(path);
                }
            }
        }
    }

    dirs::document_dir()
}

#[cfg(windows)]
fn expand_windows_env_vars(input: &str) -> String {
    let mut out = input.to_string();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        out = out.replace("%USERPROFILE%", &profile);
        out = out.replace("%userprofile%", &profile);
    }
    if let Ok(home) = std::env::var("HOMEPATH") {
        if let Ok(drive) = std::env::var("HOMEDRIVE") {
            let full = format!("{}{}", drive, home);
            out = out.replace("%HOMEDRIVE%%HOMEPATH%", &full);
        }
    }
    out
}

/// Automatically detects WeChat 4.x (`xwechat_files`), WeChat 3.x (`WeChat Files`),
/// WeCom / 企业微信 (`WXWork`), and macOS WeChat storage roots.
pub fn detect_wechat_storage(
    custom_roots: &[String],
    account_aliases: &HashMap<String, String>,
) -> WeChatDetectionResult {
    let mut candidates: Vec<(PathBuf, String)> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // 1. User-configured custom roots first
    for root in custom_roots {
        let trimmed = root.trim();
        if !trimmed.is_empty() {
            candidates.push((PathBuf::from(trimmed), "用户手动配置".to_string()));
        }
    }

    let docs_dir = get_documents_dir();

    // 2. WeChat 4.x config ini files: %APPDATA%\Tencent\xwechat\config\*.ini
    if let Ok(appdata) = std::env::var("APPDATA") {
        let config_dir = PathBuf::from(&appdata)
            .join("Tencent")
            .join("xwechat")
            .join("config");
        if config_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&config_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.eq_ignore_ascii_case("ini"))
                        .unwrap_or(false)
                    {
                        if let Ok(content) = fs::read_to_string(&p) {
                            if let Some(parsed) = parse_xwechat_ini_path(&content, docs_dir.as_deref())
                            {
                                notes.push(format!(
                                    "从微信 4.x 配置 ({}) 解析到存储目录: {}",
                                    p.file_name().unwrap_or_default().to_string_lossy(),
                                    parsed.display()
                                ));
                                candidates.push((parsed, "微信 4.x 配置文件".to_string()));
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Windows Registry: WeChat 3.x + WeCom (企业微信)
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey("Software\\Tencent\\WeChat") {
            if let Ok(save_path) = key.get_value::<String, _>("FileSavePath") {
                if let Some(resolved) = resolve_file_save_path(&save_path, docs_dir.as_deref()) {
                    notes.push(format!(
                        "从 Windows 注册表读取到微信存储路径: {}",
                        resolved.display()
                    ));
                    candidates.push((resolved, "Windows 注册表 (微信)".to_string()));
                }
            }
        }
        if let Ok(key) = hkcu.open_subkey("Software\\Tencent\\WXWork") {
            if let Ok(wxwork_path) = key.get_value::<String, _>("DataLocationPath") {
                let p = PathBuf::from(wxwork_path.trim());
                if p.is_dir() {
                    notes.push(format!(
                        "从 Windows 注册表读取到企业微信路径: {}",
                        p.display()
                    ));
                    candidates.push((p, "Windows 注册表 (企业微信)".to_string()));
                }
            }
        }
    }

    // 4. macOS standard WeChat 4.x / 3.x sandbox container paths
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            let container = home
                .join("Library")
                .join("Containers")
                .join("com.tencent.xinWeChat")
                .join("Data")
                .join("Documents");
            candidates.push((
                container.join("xwechat_files"),
                "macOS 微信 4.x 容器目录".to_string(),
            ));
            candidates.push((
                container.join("2.0b4.0.9"),
                "macOS 微信 3.x 容器目录".to_string(),
            ));
        }
    }

    // 5. Standard Documents locations (WeChat 4.x, 3.x, WeCom)
    if let Some(ref docs) = docs_dir {
        candidates.push((docs.join("xwechat_files"), "系统文档默认路径 (微信 4.x)".to_string()));
        candidates.push((docs.join("WeChat Files"), "系统文档默认路径 (微信 3.x)".to_string()));
        candidates.push((docs.join("WXWork"), "系统文档默认路径 (企业微信)".to_string()));
    }

    // 6. Common non-C drive locations on Windows
    #[cfg(windows)]
    {
        for drive in ["D", "E", "F"] {
            candidates.push((
                PathBuf::from(format!("{}:\\xwechat_files", drive)),
                format!("{} 盘常见路径 (微信 4.x)", drive),
            ));
            candidates.push((
                PathBuf::from(format!("{}:\\Documents\\xwechat_files", drive)),
                format!("{} 盘文档路径 (微信 4.x)", drive),
            ));
            candidates.push((
                PathBuf::from(format!("{}:\\WeChat Files", drive)),
                format!("{} 盘常见路径 (微信 3.x)", drive),
            ));
            candidates.push((
                PathBuf::from(format!("{}:\\WXWork", drive)),
                format!("{} 盘常见路径 (企业微信)", drive),
            ));
        }
    }

    // Deduplicate existing roots
    let mut seen_roots: HashSet<String> = HashSet::new();
    let mut detected_roots: Vec<String> = Vec::new();
    let mut accounts: Vec<DetectedAccount> = Vec::new();
    let mut seen_account_roots: HashSet<String> = HashSet::new();

    for (cand, source_note) in candidates {
        if !cand.is_dir() {
            continue;
        }
        let canonical = fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone());
        let normalized = normalize_windows_path(&canonical);
        let key = normalized.to_ascii_lowercase();
        if !seen_roots.insert(key) {
            continue;
        }

        let found = discover_accounts_under_root(&canonical, account_aliases);
        if !found.is_empty() {
            detected_roots.push(normalized.clone());
            notes.push(format!(
                "发现有效目录 [{}]: {}（{} 个账号）",
                source_note,
                normalized,
                found.len()
            ));
            for acc in found {
                let acc_key = acc.root_path.to_ascii_lowercase();
                if seen_account_roots.insert(acc_key) {
                    accounts.push(acc);
                }
            }
        }
    }

    if accounts.is_empty() {
        notes.push(
            "未自动检测到微信或企业微信文件目录，你可以在设置中手动选择 xwechat_files / WXWork 目录。"
                .to_string(),
        );
    }

    WeChatDetectionResult {
        detected_roots,
        accounts,
        detection_notes: notes,
    }
}

/// Parses WeChat 4.x ini config content to find `xwechat_files` path.
pub fn parse_xwechat_ini_path(content: &str, docs_dir: Option<&Path>) -> Option<PathBuf> {
    let trimmed = content.trim().trim_matches('\0').trim();
    if trimmed.is_empty() {
        return None;
    }

    for raw_line in trimmed.lines() {
        let line = raw_line.trim().trim_matches('\0').trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with('[')
        {
            continue;
        }

        let value = if let Some((_, rhs)) = line.split_once('=') {
            rhs.trim()
        } else {
            line
        };

        if value.eq_ignore_ascii_case("MyDocument:") || value.eq_ignore_ascii_case("MyDocument") {
            if let Some(docs) = docs_dir {
                return Some(docs.join("xwechat_files"));
            }
        } else if let Some(rest) = value
            .strip_prefix("MyDocument:")
            .or_else(|| value.strip_prefix("mydocument:"))
        {
            let rest_trimmed = rest.trim();
            if rest_trimmed.is_empty() {
                if let Some(docs) = docs_dir {
                    return Some(docs.join("xwechat_files"));
                }
            } else {
                return Some(append_xwechat_if_needed(PathBuf::from(rest_trimmed)));
            }
        } else if value.contains(":\\") || value.contains(":/") || value.starts_with('/') {
            return Some(append_xwechat_if_needed(PathBuf::from(value)));
        }
    }

    None
}

fn append_xwechat_if_needed(p: PathBuf) -> PathBuf {
    let lower = p
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if lower == "xwechat_files" || lower == "wechat files" || lower == "wxwork" {
        return p;
    }
    let with_4x = p.join("xwechat_files");
    if with_4x.is_dir() {
        return with_4x;
    }
    let with_3x = p.join("WeChat Files");
    if with_3x.is_dir() {
        return with_3x;
    }
    with_4x
}

#[cfg(windows)]
fn resolve_file_save_path(raw: &str, docs_dir: Option<&Path>) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("MyDocument:") {
        return docs_dir.map(|d| d.join("WeChat Files"));
    }
    let base = PathBuf::from(trimmed);
    let candidate_4x = base.join("xwechat_files");
    if candidate_4x.is_dir() {
        return Some(candidate_4x);
    }
    let candidate_3x = base.join("WeChat Files");
    if candidate_3x.is_dir() {
        return Some(candidate_3x);
    }
    if base.is_dir() {
        return Some(base);
    }
    None
}

/// Discovers accounts inside a root directory (`xwechat_files`, `WeChat Files`, `WXWork`, `WXWork/Data`),
/// or treats the directory itself as an account directory.
pub fn discover_accounts_under_root(
    root: &Path,
    account_aliases: &HashMap<String, String>,
) -> Vec<DetectedAccount> {
    let mut accounts = Vec::new();

    // Case A: User selected an account folder directly
    if let Some(acc) = inspect_account_dir(root, account_aliases) {
        accounts.push(acc);
        return accounts;
    }

    // Case B: Check `WXWork/Data` nested layout automatically
    let search_roots = if root.join("Data").is_dir() {
        vec![root.to_path_buf(), root.join("Data")]
    } else {
        vec![root.to_path_buf()]
    };

    for sr in search_roots {
        if let Ok(entries) = fs::read_dir(&sr) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if IGNORED_SUBDIRS.contains(&name.to_ascii_lowercase().as_str()) {
                    continue;
                }
                if let Some(acc) = inspect_account_dir(&path, account_aliases) {
                    accounts.push(acc);
                }
            }
        }
    }

    accounts.sort_by_key(|a| std::cmp::Reverse(a.total_size));
    accounts
}

fn inspect_account_dir(
    dir: &Path,
    account_aliases: &HashMap<String, String>,
) -> Option<DetectedAccount> {
    let account_id = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    // WeChat 4.x layout: <account>/msg/file and <account>/msg/video
    let file_4x = dir.join("msg").join("file");
    let video_4x = dir.join("msg").join("video");

    // WeChat 3.x layout: <account>/FileStorage/File and <account>/FileStorage/Video
    let file_3x = dir.join("FileStorage").join("File");
    let video_3x = dir.join("FileStorage").join("Video");

    // WeCom (企业微信) layout: <account>/Cache/File and <account>/Cache/Video
    let file_wecom = dir.join("Cache").join("File");
    let video_wecom = dir.join("Cache").join("Video");

    // macOS WeChat 3.x layout: <hash>/Message/MessageTemp
    let mac_3x = dir.join("Message").join("MessageTemp");

    let (version, file_dir, video_dir) = if file_4x.is_dir() || video_4x.is_dir() {
        (
            "4.x".to_string(),
            file_4x.is_dir().then(|| normalize_windows_path(&file_4x)),
            video_4x.is_dir().then(|| normalize_windows_path(&video_4x)),
        )
    } else if file_3x.is_dir() || video_3x.is_dir() {
        (
            "3.x".to_string(),
            file_3x.is_dir().then(|| normalize_windows_path(&file_3x)),
            video_3x.is_dir().then(|| normalize_windows_path(&video_3x)),
        )
    } else if file_wecom.is_dir() || video_wecom.is_dir() {
        (
            "wecom".to_string(),
            file_wecom
                .is_dir()
                .then(|| normalize_windows_path(&file_wecom)),
            video_wecom
                .is_dir()
                .then(|| normalize_windows_path(&video_wecom)),
        )
    } else if mac_3x.is_dir() {
        (
            "3.x".to_string(),
            Some(normalize_windows_path(&mac_3x)),
            None,
        )
    } else {
        return None;
    };

    let (file_count, file_size) = file_dir
        .as_deref()
        .map(|p| quick_dir_stats(Path::new(p)))
        .unwrap_or((0, 0));
    let (video_count, video_size) = video_dir
        .as_deref()
        .map(|p| quick_dir_stats(Path::new(p)))
        .unwrap_or((0, 0));

    let display_name = account_aliases
        .get(&account_id)
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| {
            if version == "wecom" {
                format!("企业微信 ({})", account_id)
            } else {
                account_id.clone()
            }
        });

    Some(DetectedAccount {
        account_id,
        display_name,
        version,
        root_path: normalize_windows_path(dir),
        file_dir,
        video_dir,
        file_count,
        video_count,
        total_size: file_size + video_size,
    })
}

fn quick_dir_stats(dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut size = 0u64;
    for entry in WalkDir::new(dir).into_iter().filter_map(Result::ok) {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                count += 1;
                size += meta.len();
            }
        }
    }
    (count, size)
}

/// Strips Windows extended-length path prefix (`\\?\`) produced by `fs::canonicalize`
/// so paths display cleanly in UI and work with Windows Explorer.
pub fn normalize_windows_path(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", stripped)
    } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        s
    }
}
