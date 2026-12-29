use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_system_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "show", "打开 WeVault 主窗口", true, None::<&str>)?;
    let scan_item = MenuItem::with_id(app, "scan", "立即扫描微信文件", true, None::<&str>)?;
    let archive_item = MenuItem::with_id(app, "archive", "执行超期自动归档", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "彻底退出 WeVault", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &scan_item, &archive_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("wevault-tray")
        .menu(&menu)
        .tooltip("WeVault · 微信文件归档管家")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "scan" => {
                show_main_window(app);
                let _ = app.emit("wevault://tray-action", "scan");
            }
            "archive" => {
                show_main_window(app);
                let _ = app.emit("wevault://tray-action", "archive");
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
