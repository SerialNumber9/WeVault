use crate::archiver;
use crate::commands::AppState;
use crate::models::AppSettings;
use crate::rules;
use crate::scanner;
use chrono::{Local, Timelike, Utc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Determines whether a scheduled auto-archive run is currently due.
pub fn is_auto_archive_due(
    settings: &AppSettings,
    last_run_unix: Option<i64>,
    now_unix: i64,
    local_hour: u32,
) -> bool {
    let mode = settings.auto_archive_schedule.as_str();
    if mode == "off" || settings.archive_root.trim().is_empty() {
        return false;
    }

    let elapsed = match last_run_unix {
        Some(prev) => now_unix.saturating_sub(prev),
        None => i64::MAX,
    };

    match mode {
        "every_6h" => elapsed >= 6 * 3600,
        "daily" => local_hour == settings.auto_archive_hour as u32 && elapsed >= 20 * 3600,
        "weekly" => local_hour == settings.auto_archive_hour as u32 && elapsed >= 6 * 86400,
        _ => false,
    }
}

/// Spawns a lightweight background Tokio loop that checks every 5 minutes
/// whether scheduled auto-archiving is due.
pub fn start_background_scheduler(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300));
        // Skip the very first immediate tick so startup stays instantaneous
        interval.tick().await;

        loop {
            interval.tick().await;
            let handle_clone = app_handle.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let state = handle_clone.state::<AppState>();
                let Ok(settings) = state.load_settings() else {
                    return;
                };
                let last_run = state.db.get_meta_i64("last_auto_archive_at").ok().flatten();
                let now_unix = Utc::now().timestamp();
                let local_hour = Local::now().hour();

                if !is_auto_archive_due(&settings, last_run, now_unix, local_hour) {
                    return;
                }

                let active_rules = state
                    .db
                    .load_rules(rules::default_rules())
                    .unwrap_or_else(|_| rules::default_rules());

                let _ = scanner::scan_and_index(&state.db, &settings, &active_rules, |_| {});
                if let Ok(res) = archiver::execute_archive(
                    &state.db,
                    &settings,
                    None,
                    None,
                    None,
                    "auto",
                    |_| {},
                ) {
                    let _ = state.db.set_meta_i64("last_auto_archive_at", now_unix);
                    let _ = handle_clone.emit("wevault://auto-archive-completed", &res);
                }
            })
            .await;
        }
    });
}
