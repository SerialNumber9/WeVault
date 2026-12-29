/// Manages Windows login autostart via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_launch_on_startup(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
            .map_err(|e| format!("无法访问开机自启动注册表项: {}", e))?;

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("无法获取当前程序路径: {}", e))?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            key.set_value("WeVault", &cmd)
                .map_err(|e| format!("写入开机自启动项失败: {}", e))?;
        } else {
            let _ = key.delete_value("WeVault");
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
    Ok(())
}
