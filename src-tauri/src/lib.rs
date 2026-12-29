pub mod archiver;
pub mod autostart;
pub mod cleaner;
pub mod commands;
pub mod db;
pub mod dedup;
pub mod detector;
pub mod extractor;
pub mod models;
pub mod quarantine;
pub mod rules;
pub mod scanner;
pub mod scheduler;
pub mod source_resolver;
pub mod tray;
pub mod watcher;

#[cfg(test)]
mod tests;

use commands::{build_default_dirs, AppState};
use db::Database;
use std::sync::{Arc, Mutex};
use tauri::{Manager, WindowEvent};
use watcher::LiveWatcherState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let start_minimized = std::env::args().any(|a| a == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("wevault"));
            let db_path = data_dir.join("wevault.db");
            let db = Arc::new(
                Database::open(&db_path).expect("failed to initialize WeVault SQLite database"),
            );
            let watcher_state = Arc::new(Mutex::new(LiveWatcherState::default()));
            let (default_archive_dir, default_quarantine_dir) = build_default_dirs();

            app.manage(AppState {
                db,
                watcher: watcher_state.clone(),
                default_archive_dir,
                default_quarantine_dir,
            });

            if start_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            // Initialize Windows system tray, live filesystem watcher, and auto-archive scheduler
            let _ = tray::setup_system_tray(app.handle());
            watcher::reload_live_watcher(app.handle(), &watcher_state);
            scheduler::start_background_scheduler(app.handle().clone());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let minimize_to_tray = state
                    .load_settings()
                    .map(|s| s.minimize_to_tray)
                    .unwrap_or(true);
                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_watcher_status,
            commands::get_rules,
            commands::save_rules,
            commands::apply_rules_all,
            commands::detect_wechat,
            commands::scan_files,
            commands::get_dashboard_stats,
            commands::search_files,
            commands::get_source_facets,
            commands::update_file_metadata,
            commands::batch_update_metadata,
            commands::get_file_preview,
            commands::preview_archive,
            commands::execute_archive,
            commands::list_migration_batches,
            commands::rollback_batch,
            commands::find_duplicates,
            commands::cleanup_duplicates,
            commands::list_quarantined_files,
            commands::restore_quarantined,
            commands::purge_quarantined,
            commands::scan_wechat_caches,
            commands::clean_wechat_caches,
            commands::export_csv,
            commands::open_file,
            commands::reveal_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running WeVault application");
}
