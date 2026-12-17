use crate::engine::DownloadManager;
use tauri::{AppHandle, Emitter};
use tokio::time::Duration;

const WATCHED_EXTENSIONS: &[&str] = &[
    ".zip", ".rar", ".7z", ".tar", ".gz", ".iso", ".exe", ".msi", ".msix", ".mp4", ".mkv",
    ".webm", ".mov", ".avi", ".mp3", ".flac", ".wav", ".m4a", ".pdf", ".dmg", ".apk", ".m3u8",
    ".mpd",
];

fn is_downloadable_url(text: &str) -> bool {
    let trimmed = text.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return false;
    }
    if trimmed.contains(char::is_whitespace) || trimmed.len() > 2048 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let path_part = lower.split('?').next().unwrap_or(&lower);
    if WATCHED_EXTENSIONS.iter().any(|ext| path_part.ends_with(ext)) {
        return true;
    }
    // Also detect popular video sites for quick capture
    lower.contains("youtube.com/watch")
        || lower.contains("youtu.be/")
        || lower.contains("vimeo.com/")
}

pub fn start_clipboard_watcher(mgr: DownloadManager, app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_seen = String::new();
        // Initialize last_seen with current clipboard so we don't trigger on app launch
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(text) = cb.get_text() {
                last_seen = text;
            }
        }

        loop {
            tokio::time::sleep(Duration::from_millis(900)).await;
            let settings = mgr.get_settings().await;
            if !settings.clipboard_watcher_enabled {
                continue;
            }

            let text_opt = tokio::task::spawn_blocking(|| {
                arboard::Clipboard::new()
                    .ok()
                    .and_then(|mut cb| cb.get_text().ok())
            })
            .await
            .ok()
            .flatten();

            if let Some(text) = text_opt {
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() && trimmed != last_seen {
                    last_seen = trimmed.clone();
                    if is_downloadable_url(&trimmed) {
                        let _ = app.emit("clipboard-url", &trimmed);
                    }
                }
            }
        }
    });
}
