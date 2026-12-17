use crate::bridge::{write_bridge_info, PendingEventsPayload, PendingIncoming};
use crate::engine::DownloadManager;
use crate::media::{
    check_sidecars, probe_media, start_media_download, DownloadMediaRequest, SidecarStatus,
};
use crate::models::{
    AddDownloadRequest, AppSettings, DownloadHeaders, DownloadTask, MediaInfo, ProbeResult,
    QueueConfig,
};
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn frontend_ready(
    pending: State<'_, PendingIncoming>,
) -> Result<PendingEventsPayload, String> {
    Ok(pending.mark_ready_and_drain().await)
}

#[tauri::command]
pub async fn list_downloads(mgr: State<'_, DownloadManager>) -> Result<Vec<DownloadTask>, String> {
    mgr.list_downloads()
}

#[tauri::command]
pub async fn probe_download_url(
    mgr: State<'_, DownloadManager>,
    url: String,
    headers: Option<DownloadHeaders>,
) -> Result<ProbeResult, String> {
    mgr.probe(&url, headers).await
}

#[tauri::command]
pub async fn add_download(
    app: AppHandle,
    mgr: State<'_, DownloadManager>,
    req: AddDownloadRequest,
) -> Result<DownloadTask, String> {
    let task = mgr.add_download(req).await?;
    let _ = app.emit("download-added", &task);
    Ok(task)
}

#[tauri::command]
pub async fn pause_download(mgr: State<'_, DownloadManager>, id: String) -> Result<(), String> {
    mgr.pause_download(&id).await
}

#[tauri::command]
pub async fn resume_download(mgr: State<'_, DownloadManager>, id: String) -> Result<(), String> {
    mgr.resume_download(&id).await
}

#[tauri::command]
pub async fn pause_all_downloads(mgr: State<'_, DownloadManager>) -> Result<(), String> {
    mgr.pause_all().await
}

#[tauri::command]
pub async fn resume_all_downloads(mgr: State<'_, DownloadManager>) -> Result<(), String> {
    mgr.resume_all().await
}

#[tauri::command]
pub async fn cancel_download(mgr: State<'_, DownloadManager>, id: String) -> Result<(), String> {
    mgr.cancel_download(&id).await
}

#[tauri::command]
pub async fn delete_download(
    mgr: State<'_, DownloadManager>,
    id: String,
    delete_file: bool,
) -> Result<(), String> {
    mgr.delete_download(&id, delete_file).await
}

#[tauri::command]
pub async fn set_task_speed_limit(
    mgr: State<'_, DownloadManager>,
    id: String,
    bps: u64,
) -> Result<(), String> {
    mgr.set_task_speed_limit(&id, bps).await
}

#[tauri::command]
pub async fn refresh_download_url(
    mgr: State<'_, DownloadManager>,
    id: String,
    new_url: String,
    headers: Option<DownloadHeaders>,
    resume_after: bool,
) -> Result<DownloadTask, String> {
    mgr.refresh_download_url(&id, &new_url, headers, resume_after)
        .await
}

#[tauri::command]
pub async fn get_settings(mgr: State<'_, DownloadManager>) -> Result<AppSettings, String> {
    Ok(mgr.get_settings().await)
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    mgr: State<'_, DownloadManager>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let updated = mgr.update_settings(settings).await?;
    let _ = crate::autostart::set_start_with_windows(updated.start_with_windows);
    write_bridge_info(updated.bridge_port, &updated.bridge_token);
    let _ = app.emit("settings-updated", &updated);
    Ok(updated)
}

#[tauri::command]
pub async fn get_queue_config(mgr: State<'_, DownloadManager>) -> Result<QueueConfig, String> {
    Ok(mgr.get_queue_config().await)
}

#[tauri::command]
pub async fn update_queue_config(
    mgr: State<'_, DownloadManager>,
    config: QueueConfig,
) -> Result<QueueConfig, String> {
    mgr.update_queue_config(config).await
}

#[tauri::command]
pub async fn check_media_sidecars() -> Result<SidecarStatus, String> {
    Ok(check_sidecars())
}

#[tauri::command]
pub async fn probe_media_url(
    url: String,
    headers: Option<DownloadHeaders>,
) -> Result<MediaInfo, String> {
    probe_media(&url, headers).await
}

#[tauri::command]
pub async fn download_media(
    app: AppHandle,
    mgr: State<'_, DownloadManager>,
    req: DownloadMediaRequest,
) -> Result<DownloadTask, String> {
    let task = start_media_download(mgr.inner().clone(), req).await?;
    let _ = app.emit("download-added", &task);
    Ok(task)
}

#[tauri::command]
pub async fn open_downloaded_file(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()
            .map_err(|e| format!("Dosya açılamadı: {}", e))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Ok(())
    }
}

#[tauri::command]
pub async fn open_in_folder(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .args(["/select,", &path])
            .spawn()
            .map_err(|e| format!("Klasör açılamadı: {}", e))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Ok(())
    }
}
