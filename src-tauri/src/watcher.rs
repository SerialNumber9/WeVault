use crate::commands::AppState;
use crate::detector::{detect_wechat_storage, normalize_windows_path};
use crate::models::LiveWatcherStatus;
use crate::rules;
use crate::scanner;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Default)]
pub struct LiveWatcherState {
    pub active: bool,
    pub watched_dirs: usize,
    pub last_event_file: Option<String>,
    _watcher: Option<RecommendedWatcher>,
}

pub type SharedWatcher = Arc<Mutex<LiveWatcherState>>;

pub fn get_watcher_status(shared: &SharedWatcher) -> LiveWatcherStatus {
    match shared.lock() {
        Ok(guard) => LiveWatcherStatus {
            active: guard.active,
            watched_dirs: guard.watched_dirs,
            last_event_file: guard.last_event_file.clone(),
        },
        Err(_) => LiveWatcherStatus {
            active: false,
            watched_dirs: 0,
            last_event_file: None,
        },
    }
}

/// Starts or reloads the native OS filesystem watcher on all detected WeChat/WeCom
/// file directories so newly received files are indexed automatically.
pub fn reload_live_watcher(app: &AppHandle, shared: &SharedWatcher) {
    let state = app.state::<AppState>();
    let Ok(settings) = state.load_settings() else {
        return;
    };

    if !settings.enable_live_watcher {
        if let Ok(mut guard) = shared.lock() {
            guard.active = false;
            guard.watched_dirs = 0;
            guard._watcher = None;
        }
        return;
    }

    let detection = detect_wechat_storage(&settings.wechat_roots, &settings.account_aliases);
    let mut dirs_to_watch: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for acc in &detection.accounts {
        if let Some(ref fdir) = acc.file_dir {
            let p = PathBuf::from(fdir);
            if p.is_dir() && seen.insert(normalize_windows_path(&p).to_ascii_lowercase()) {
                dirs_to_watch.push(p);
            }
        }
        if settings.include_videos {
            if let Some(ref vdir) = acc.video_dir {
                let p = PathBuf::from(vdir);
                if p.is_dir() && seen.insert(normalize_windows_path(&p).to_ascii_lowercase()) {
                    dirs_to_watch.push(p);
                }
            }
        }
    }

    if dirs_to_watch.is_empty() {
        if let Ok(mut guard) = shared.lock() {
            guard.active = false;
            guard.watched_dirs = 0;
            guard._watcher = None;
        }
        return;
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let watcher_res = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if let Ok(event) = res {
            match event.kind {
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
                    if let Some(first_path) = event.paths.first() {
                        let name = first_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        if !name.is_empty()
                            && !name.ends_with(".tmp")
                            && !name.ends_with(".wevault.hl")
                            && !name.ends_with(".wevault.bak")
                        {
                            let _ = tx.send(name);
                        }
                    }
                }
                _ => {}
            }
        }
    });

    let Ok(mut watcher) = watcher_res else {
        return;
    };

    let mut watched_count = 0usize;
    for dir in &dirs_to_watch {
        if watcher.watch(dir, RecursiveMode::Recursive).is_ok() {
            watched_count += 1;
        }
    }

    if let Ok(mut guard) = shared.lock() {
        guard.active = watched_count > 0;
        guard.watched_dirs = watched_count;
        guard._watcher = Some(watcher);
    }

    // Debounced background sync task: waits 2.5s after burst of file events before incremental re-scan
    let app_clone = app.clone();
    let shared_clone = shared.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_trigger = Instant::now() - Duration::from_secs(60);
        while let Some(mut latest_name) = rx.recv().await {
            // Drain burst events for 2.5 seconds
            let deadline = tokio::time::Instant::now() + Duration::from_millis(2500);
            while let Ok(Some(next_name)) = tokio::time::timeout_at(deadline, rx.recv()).await {
                latest_name = next_name;
            }

            if last_trigger.elapsed() < Duration::from_secs(4) {
                continue;
            }
            last_trigger = Instant::now();

            if let Ok(mut guard) = shared_clone.lock() {
                guard.last_event_file = Some(latest_name.clone());
            }

            let app_inner = app_clone.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let state = app_inner.state::<AppState>();
                let Ok(settings) = state.load_settings() else {
                    return;
                };
                if !settings.enable_live_watcher {
                    return;
                }
                let active_rules = state
                    .db
                    .load_rules(rules::default_rules())
                    .unwrap_or_else(|_| rules::default_rules());
                if let Ok(summary) =
                    scanner::scan_and_index(&state.db, &settings, &active_rules, |_| {})
                {
                    if summary.newly_indexed > 0 || summary.removed_missing > 0 {
                        let _ = app_inner.emit("wevault://live-indexed", &latest_name);
                    }
                }
            })
            .await;
        }
    });
}
