//! Native Windows 10/11 Toast Notifications with "Dosyayı Aç" and "Klasörü Aç" protocol actions.

use std::path::Path;

#[cfg(target_os = "windows")]
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(target_os = "windows")]
fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let encoded = percent_encoding::utf8_percent_encode(&raw, percent_encoding::NON_ALPHANUMERIC);
    // Keep drive colon and slashes unencoded for Windows Shell file:/// URIs
    let clean = encoded
        .to_string()
        .replace("%3A", ":")
        .replace("%2F", "/");
    format!("file:///{}", clean.trim_start_matches('/'))
}

/// Show a non-blocking Windows Toast notification when a download finishes.
pub fn show_download_completed_toast(filename: &str, file_path: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let path = Path::new(file_path);
        let folder = path.parent().unwrap_or(path);

        let file_uri = escape_xml(&path_to_file_uri(path));
        let folder_uri = escape_xml(&path_to_file_uri(folder));
        let safe_name = escape_xml(filename);

        let toast_xml = format!(
            r#"<toast launch="{file_uri}" activationType="protocol"><visual><binding template="ToastGeneric"><text>İndirme Tamamlandı</text><text>{safe_name}</text></binding></visual><actions><action content="Dosyayı Aç" activationType="protocol" arguments="{file_uri}" /><action content="Klasörü Aç" activationType="protocol" arguments="{folder_uri}" /></actions></toast>"#
        );

        let ps_script = format!(
            r#"$ErrorActionPreference='SilentlyContinue'
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml(@'
{toast_xml}
'@)
$toast = New-Object Windows.UI.Notifications.ToastNotification $xml
$appId = 'VeloDM'
$reg = 'HKCU:\Software\Classes\AppUserModelId\VeloDM'
if (-not (Test-Path $reg)) {{
  New-Item -Path $reg -Force | Out-Null
  Set-ItemProperty -Path $reg -Name 'DisplayName' -Value 'VeloDM'
}}
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($toast)"#
        );

        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &ps_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (filename, file_path);
    }
}
