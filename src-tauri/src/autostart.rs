//! Manages the Windows Run registry entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)
//! so VeloDM can start silently in the system tray (`--minimized`) on login.

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const VALUE_NAME: &str = "VeloDM";

pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Uygulama yolu alınamadı: {}", e))?;
            let cmd_val = format!("\"{}\" --minimized", exe.to_string_lossy());
            let out = std::process::Command::new("reg.exe")
                .args(["add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &cmd_val, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Registry güncellenemedi: {}", e))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
        } else {
            let _ = std::process::Command::new("reg.exe")
                .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Ok(())
    }
}
