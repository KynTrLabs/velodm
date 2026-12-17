pub mod fs_utils;
pub mod limiter;
pub mod probe;
pub mod worker;

use crate::db::Database;
use crate::engine::fs_utils::{resolve_target_dir, resolve_unique_path, temp_part_path};
use crate::engine::limiter::RateLimiter;
use crate::engine::probe::{build_http_client, probe_url};
use crate::engine::worker::{compute_segments, run_download_task, StopReason};
use crate::models::{
    AddDownloadRequest, AppSettings, DownloadHeaders, DownloadStatus, DownloadTask,
    PostCompletionAction, ProbeResult, ProgressEvent, QueueConfig,
};
use reqwest::Client;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};
use tokio_util::sync::CancellationToken;

struct ActiveHandle {
    cancel_token: CancellationToken,
    pause_flag: Arc<AtomicBool>,
    task_limiter: RateLimiter,
}

#[derive(Clone)]
pub struct DownloadManager {
    pub db: Database,
    pub client: Client,
    pub global_limiter: RateLimiter,
    pub progress_tx: broadcast::Sender<ProgressEvent>,
    active: Arc<Mutex<HashMap<String, ActiveHandle>>>,
    settings: Arc<Mutex<AppSettings>>,
    queue_config: Arc<Mutex<QueueConfig>>,
}

impl DownloadManager {
    pub fn new(db: Database) -> Result<Self, String> {
        let _ = db.reset_interrupted_downloads();
        let settings = db.load_settings().map_err(|e| e.to_string())?;
        let queue_config = db.load_queue_config().map_err(|e| e.to_string())?;
        let client = build_http_client().map_err(|e| e.to_string())?;
        let global_limiter = RateLimiter::new(settings.global_speed_limit_bps);
        let (progress_tx, _) = broadcast::channel(512);

        Ok(Self {
            db,
            client,
            global_limiter,
            progress_tx,
            active: Arc::new(Mutex::new(HashMap::new())),
            settings: Arc::new(Mutex::new(settings)),
            queue_config: Arc::new(Mutex::new(queue_config)),
        })
    }

    pub fn subscribe_progress(&self) -> broadcast::Receiver<ProgressEvent> {
        self.progress_tx.subscribe()
    }

    pub async fn get_settings(&self) -> AppSettings {
        self.settings.lock().await.clone()
    }

    pub async fn update_settings(&self, new_settings: AppSettings) -> Result<AppSettings, String> {
        self.db
            .save_settings(&new_settings)
            .map_err(|e| e.to_string())?;
        self.global_limiter
            .set_rate(new_settings.global_speed_limit_bps);
        *self.settings.lock().await = new_settings.clone();
        Ok(new_settings)
    }

    pub async fn set_global_speed_limit(&self, bps: u64) -> Result<AppSettings, String> {
        let mut s = self.get_settings().await;
        s.global_speed_limit_bps = bps;
        self.update_settings(s).await
    }

    pub async fn get_queue_config(&self) -> QueueConfig {
        self.queue_config.lock().await.clone()
    }

    pub async fn update_queue_config(&self, cfg: QueueConfig) -> Result<QueueConfig, String> {
        self.db.save_queue_config(&cfg).map_err(|e| e.to_string())?;
        *self.queue_config.lock().await = cfg.clone();
        self.promote_queue().await;
        Ok(cfg)
    }

    pub async fn probe(
        &self,
        url: &str,
        headers: Option<DownloadHeaders>,
    ) -> Result<ProbeResult, String> {
        let h = headers.unwrap_or_default();
        probe_url(&self.client, url, &h).await
    }

    pub fn list_downloads(&self) -> Result<Vec<DownloadTask>, String> {
        self.db.list_downloads().map_err(|e| e.to_string())
    }

    pub fn get_download(&self, id: &str) -> Result<Option<DownloadTask>, String> {
        self.db.get_download(id).map_err(|e| e.to_string())
    }

    pub async fn active_count(&self) -> usize {
        self.active.lock().await.len()
    }

    pub async fn register_external_handle(
        &self,
        id: &str,
        cancel_token: CancellationToken,
        pause_flag: Arc<AtomicBool>,
    ) -> bool {
        let mut map = self.active.lock().await;
        if map.contains_key(id) {
            return false;
        }
        map.insert(
            id.to_string(),
            ActiveHandle {
                cancel_token,
                pause_flag,
                task_limiter: RateLimiter::new(0),
            },
        );
        true
    }

    pub async fn unregister_external_handle(&self, id: &str) {
        self.active.lock().await.remove(id);
    }

    /// Refresh an expired download URL (e.g. HTTP 403/410) while preserving downloaded byte offsets.
    pub async fn refresh_download_url(
        &self,
        id: &str,
        new_url: &str,
        new_headers: Option<DownloadHeaders>,
        resume_after: bool,
    ) -> Result<DownloadTask, String> {
        let _ = self.pause_download(id).await;
        for _ in 0..20 {
            if !self.active.lock().await.contains_key(id) {
                break;
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(25)).await;
        }

        let existing = self
            .db
            .get_download(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("İndirme bulunamadı: {}", id))?;

        let merged_headers = match new_headers {
            Some(mut h) => {
                // Preserve any internal media metadata keys if present
                for (k, v) in &existing.headers.custom {
                    if k.starts_with("__velo_media_") {
                        h.custom.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
                h
            }
            None => existing.headers.clone(),
        };

        if !existing.is_media_task {
            let probe = probe_url(&self.client, new_url, &merged_headers).await?;
            if existing.total_bytes > 0
                && probe.total_bytes > 0
                && existing.total_bytes != probe.total_bytes
            {
                return Err(format!(
                    "Dosya boyutu uyuşmuyor (eski: {} bayt, yeni: {} bayt). Farklı bir dosya olabilir.",
                    existing.total_bytes, probe.total_bytes
                ));
            }
            if existing.downloaded_bytes > 0 && !probe.accept_ranges {
                return Err(
                    "Yeni sunucu Range (devam etme) desteklemiyor; kaldığı yerden devam edilemez."
                        .to_string(),
                );
            }
            self.db
                .update_download_url(id, &probe.final_url, &merged_headers, probe.etag.as_deref())
                .map_err(|e| e.to_string())?;
        } else {
            self.db
                .update_download_url(id, new_url, &merged_headers, None)
                .map_err(|e| e.to_string())?;
        }

        self.db
            .update_download_status(id, DownloadStatus::Paused, None, None)
            .map_err(|e| e.to_string())?;

        if resume_after {
            self.resume_download(id).await?;
        }

        self.db
            .get_download(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task disappeared after refresh".to_string())
    }

    pub async fn add_download(&self, req: AddDownloadRequest) -> Result<DownloadTask, String> {
        let settings = self.get_settings().await;
        let headers = req.headers.unwrap_or_default();

        // Probe server for real metadata
        let probe = probe_url(&self.client, &req.url, &headers).await?;

        let raw_filename = req
            .filename
            .filter(|f| !f.trim().is_empty())
            .unwrap_or(probe.filename);
        let category = req.category.unwrap_or(probe.suggested_category);

        let target_dir = match req.save_dir.filter(|d| !d.trim().is_empty()) {
            Some(custom) => std::path::PathBuf::from(custom),
            None => resolve_target_dir(
                &settings.default_download_dir,
                category,
                settings.auto_categorize,
            ),
        };

        std::fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Failed to create target directory: {}", e))?;

        let (unique_name, final_path) = resolve_unique_path(&target_dir, &raw_filename);
        let segments_count = req
            .segments_count
            .unwrap_or(settings.default_segments)
            .clamp(1, 16);

        let id = uuid::Uuid::new_v4().to_string();
        let segments = compute_segments(&id, probe.total_bytes, probe.accept_ranges, segments_count);

        let task = DownloadTask {
            id: id.clone(),
            url: probe.final_url,
            filename: unique_name,
            save_dir: target_dir.to_string_lossy().to_string(),
            file_path: final_path.to_string_lossy().to_string(),
            category,
            status: DownloadStatus::Queued,
            total_bytes: probe.total_bytes,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            segments_count: segments.len() as u32,
            accept_ranges: probe.accept_ranges,
            etag: probe.etag,
            mime_type: probe.mime_type,
            headers,
            speed_limit_bps: req.speed_limit_bps.unwrap_or(0),
            error_message: None,
            is_media_task: false,
            created_at: chrono::Utc::now().timestamp(),
            completed_at: None,
            segments,
        };

        self.db.insert_download(&task).map_err(|e| e.to_string())?;

        if req.start_immediately {
            self.start_or_queue(&id).await?;
        } else {
            // Emit queued event
            let _ = self.progress_tx.send(ProgressEvent {
                download_id: task.id.clone(),
                status: DownloadStatus::Queued,
                total_bytes: task.total_bytes,
                downloaded_bytes: 0,
                speed_bps: 0,
                eta_seconds: None,
                segments: task.segments.clone(),
                error_message: None,
            });
        }

        self.db
            .get_download(&id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Task disappeared after insert".to_string())
    }

    pub async fn start_or_queue(&self, id: &str) -> Result<(), String> {
        let max_concurrent = self.queue_config.lock().await.max_concurrent.max(1) as usize;
        let is_active = self.active.lock().await.contains_key(id);
        if is_active {
            return Ok(());
        }
        let current_active = self.active.lock().await.len();
        if current_active >= max_concurrent {
            self.db
                .update_download_status(id, DownloadStatus::Queued, None, None)
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        self.spawn_task(id).await
    }

    pub async fn resume_download(&self, id: &str) -> Result<(), String> {
        self.start_or_queue(id).await
    }

    async fn spawn_task(&self, id: &str) -> Result<(), String> {
        let task = self
            .db
            .get_download(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Download not found: {}", id))?;

        if task.status == DownloadStatus::Completed {
            return Ok(());
        }

        if task.is_media_task {
            return crate::media::spawn_media_runner(self.clone(), task).await;
        }

        let cancel_token = CancellationToken::new();
        let pause_flag = Arc::new(AtomicBool::new(false));
        let task_limiter = RateLimiter::new(task.speed_limit_bps);

        {
            let mut map = self.active.lock().await;
            if map.contains_key(id) {
                return Ok(());
            }
            map.insert(
                id.to_string(),
                ActiveHandle {
                    cancel_token: cancel_token.clone(),
                    pause_flag: pause_flag.clone(),
                    task_limiter: task_limiter.clone(),
                },
            );
        }

        let mgr = self.clone();
        let task_id = id.to_string();
        let filename_for_toast = task.filename.clone();
        let filepath_for_toast = task.file_path.clone();

        tokio::spawn(async move {
            let (reason, _err) = run_download_task(
                mgr.client.clone(),
                mgr.db.clone(),
                task,
                mgr.global_limiter.clone(),
                task_limiter,
                cancel_token,
                pause_flag,
                mgr.progress_tx.clone(),
            )
            .await;

            mgr.active.lock().await.remove(&task_id);
            mgr.promote_queue().await;

            if reason == StopReason::Completed {
                #[cfg(not(test))]
                crate::notify::show_download_completed_toast(
                    &filename_for_toast,
                    &filepath_for_toast,
                );
                #[cfg(test)]
                let _ = (&filename_for_toast, &filepath_for_toast);
                mgr.check_post_completion_action().await;
            }
        });

        Ok(())
    }

    pub async fn pause_download(&self, id: &str) -> Result<(), String> {
        let maybe_handle = {
            let map = self.active.lock().await;
            map.get(id).map(|h| (h.pause_flag.clone(), h.cancel_token.clone()))
        };

        if let Some((pause_flag, cancel_token)) = maybe_handle {
            pause_flag.store(true, Ordering::Relaxed);
            cancel_token.cancel();
        } else {
            self.db
                .update_download_status(id, DownloadStatus::Paused, None, None)
                .map_err(|e| e.to_string())?;
            if let Ok(Some(t)) = self.db.get_download(id) {
                let _ = self.progress_tx.send(ProgressEvent {
                    download_id: t.id,
                    status: DownloadStatus::Paused,
                    total_bytes: t.total_bytes,
                    downloaded_bytes: t.downloaded_bytes,
                    speed_bps: 0,
                    eta_seconds: None,
                    segments: t.segments,
                    error_message: None,
                });
            }
        }
        Ok(())
    }

    pub async fn pause_all(&self) -> Result<(), String> {
        let handles: Vec<(Arc<AtomicBool>, CancellationToken)> = {
            let map = self.active.lock().await;
            map.values()
                .map(|h| (h.pause_flag.clone(), h.cancel_token.clone()))
                .collect()
        };
        for (pf, ct) in handles {
            pf.store(true, Ordering::Relaxed);
            ct.cancel();
        }
        if let Ok(tasks) = self.db.list_downloads() {
            for t in tasks {
                if t.status == DownloadStatus::Queued {
                    let _ = self
                        .db
                        .update_download_status(&t.id, DownloadStatus::Paused, None, None);
                }
            }
        }
        Ok(())
    }

    pub async fn resume_all(&self) -> Result<(), String> {
        let tasks = self.db.list_downloads().map_err(|e| e.to_string())?;
        for t in tasks {
            if t.status == DownloadStatus::Paused || t.status == DownloadStatus::Queued {
                let _ = self.start_or_queue(&t.id).await;
            }
        }
        Ok(())
    }

    pub async fn cancel_download(&self, id: &str) -> Result<(), String> {
        let maybe_handle = {
            let map = self.active.lock().await;
            map.get(id).map(|h| (h.pause_flag.clone(), h.cancel_token.clone()))
        };

        if let Some((pause_flag, cancel_token)) = maybe_handle {
            pause_flag.store(false, Ordering::Relaxed);
            cancel_token.cancel();
        } else {
            if let Ok(Some(t)) = self.db.get_download(id) {
                let part = temp_part_path(Path::new(&t.file_path));
                let _ = tokio::fs::remove_file(&part).await;
            }
            self.db
                .update_download_status(id, DownloadStatus::Cancelled, None, None)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub async fn delete_download(&self, id: &str, delete_file: bool) -> Result<(), String> {
        let _ = self.cancel_download(id).await;
        // Wait briefly for worker cleanup if it was running
        for _ in 0..20 {
            if !self.active.lock().await.contains_key(id) {
                break;
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(25)).await;
        }

        if let Ok(Some(t)) = self.db.get_download(id) {
            let part = temp_part_path(Path::new(&t.file_path));
            let _ = tokio::fs::remove_file(&part).await;
            if delete_file {
                let _ = tokio::fs::remove_file(&t.file_path).await;
            }
        }

        self.db.delete_download(id).map_err(|e| e.to_string())
    }

    pub async fn set_task_speed_limit(&self, id: &str, bps: u64) -> Result<(), String> {
        self.db
            .update_download_speed_limit(id, bps)
            .map_err(|e| e.to_string())?;
        if let Some(h) = self.active.lock().await.get(id) {
            h.task_limiter.set_rate(bps);
        }
        Ok(())
    }

    pub fn promote_queue(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let max_concurrent = self.queue_config.lock().await.max_concurrent.max(1) as usize;
            let current_active = self.active.lock().await.len();
            if current_active >= max_concurrent {
                return;
            }
            let slots = max_concurrent - current_active;
            if let Ok(mut tasks) = self.db.list_downloads() {
                // Start oldest queued tasks first
                tasks.reverse();
                let mut started = 0;
                for t in tasks {
                    if started >= slots {
                        break;
                    }
                    if t.status == DownloadStatus::Queued {
                        if self.spawn_task(&t.id).await.is_ok() {
                            started += 1;
                        }
                    }
                }
            }
        })
    }

    async fn check_post_completion_action(&self) {
        let cfg = self.queue_config.lock().await.clone();
        if cfg.post_action == PostCompletionAction::None {
            return;
        }
        if !self.active.lock().await.is_empty() {
            return;
        }
        let has_remaining = self
            .db
            .list_downloads()
            .map(|list| {
                list.iter()
                    .any(|t| matches!(t.status, DownloadStatus::Downloading | DownloadStatus::Queued))
            })
            .unwrap_or(true);

        if !has_remaining {
            execute_post_completion_action(cfg.post_action);
        }
    }
}

pub fn execute_post_completion_action(action: PostCompletionAction) {
    #[cfg(target_os = "windows")]
    {
        match action {
            PostCompletionAction::Shutdown => {
                let _ = std::process::Command::new("shutdown")
                    .args(["/s", "/t", "30", "/c", "VeloDM: All downloads completed."])
                    .spawn();
            }
            PostCompletionAction::Sleep => {
                let _ = std::process::Command::new("rundll32.exe")
                    .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                    .spawn();
            }
            PostCompletionAction::None => {}
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = action;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use axum::body::Body;
    use axum::extract::State;
    use axum::http::{header, HeaderMap, StatusCode};
    use axum::response::Response;
    use axum::routing::get;
    use axum::Router;
    use tokio::net::TcpListener;

    async fn serve_file_range(
        State(data): State<Arc<Vec<u8>>>,
        headers: HeaderMap,
    ) -> Response {
        let total = data.len();
        if let Some(range_hdr) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
            if let Some(spec) = range_hdr.strip_prefix("bytes=") {
                let parts: Vec<&str> = spec.split('-').collect();
                if parts.len() == 2 {
                    let start: usize = parts[0].parse().unwrap_or(0);
                    let end: usize = parts[1]
                        .parse()
                        .unwrap_or(total.saturating_sub(1))
                        .min(total.saturating_sub(1));
                    let slice = data[start..=end].to_vec();
                    return Response::builder()
                        .status(StatusCode::PARTIAL_CONTENT)
                        .header(header::ACCEPT_RANGES, "bytes")
                        .header(header::CONTENT_LENGTH, slice.len())
                        .header(
                            header::CONTENT_RANGE,
                            format!("bytes {}-{}/{}", start, end, total),
                        )
                        .header(
                            header::CONTENT_DISPOSITION,
                            "attachment; filename=\"test-archive.zip\"",
                        )
                        .body(Body::from(slice))
                        .unwrap();
                }
            }
        }
        Response::builder()
            .status(StatusCode::OK)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_LENGTH, total)
            .header(
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"test-archive.zip\"",
            )
            .body(Body::from(data.as_ref().clone()))
            .unwrap()
    }

    async fn serve_file_no_range(State(data): State<Arc<Vec<u8>>>) -> Response {
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, data.len())
            .body(Body::from(data.as_ref().clone()))
            .unwrap()
    }

    #[tokio::test]
    async fn test_multi_segment_download_and_pause_resume() {
        // 2 MB deterministic payload
        let payload: Vec<u8> = (0..(2 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
        let state = Arc::new(payload.clone());

        let app = Router::new()
            .route("/file.zip", get(serve_file_range).head(serve_file_range))
            .route("/single.bin", get(serve_file_no_range).head(serve_file_no_range))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let tmp_dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let mgr = DownloadManager::new(db).unwrap();

        // 1. Multi-segment (8 segments) with rate limit, pause mid-way, then resume to completion
        let task = mgr
            .add_download(AddDownloadRequest {
                url: format!("http://{}/file.zip", addr),
                filename: None,
                save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                category: None,
                segments_count: Some(8),
                speed_limit_bps: Some(1_500_000), // 1.5 MB/s so pause catches mid-flight
                headers: None,
                start_immediately: true,
            })
            .await
            .unwrap();

        assert_eq!(task.filename, "test-archive.zip");
        assert_eq!(task.segments.len(), 8);
        assert!(task.accept_ranges);

        tokio::time::sleep(Duration::from_millis(350)).await;
        mgr.pause_download(&task.id).await.unwrap();

        // Wait until paused
        for _ in 0..40 {
            let cur = mgr.get_download(&task.id).unwrap().unwrap();
            if cur.status == DownloadStatus::Paused || cur.status == DownloadStatus::Completed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // Remove speed limit and resume
        mgr.set_task_speed_limit(&task.id, 0).await.unwrap();
        mgr.resume_download(&task.id).await.unwrap();

        // Wait for completion
        let mut completed = false;
        for _ in 0..100 {
            let cur = mgr.get_download(&task.id).unwrap().unwrap();
            if cur.status == DownloadStatus::Completed {
                completed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(completed, "Multi-segment download did not complete");

        let downloaded_bytes = std::fs::read(&task.file_path).unwrap();
        assert_eq!(downloaded_bytes.len(), payload.len());
        assert_eq!(downloaded_bytes, payload, "Downloaded bytes mismatch!");

        // 2. Duplicate filename conflict resolution (`test-archive (1).zip`)
        let task2 = mgr
            .add_download(AddDownloadRequest {
                url: format!("http://{}/file.zip", addr),
                filename: None,
                save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                category: None,
                segments_count: Some(4),
                speed_limit_bps: Some(0),
                headers: None,
                start_immediately: true,
            })
            .await
            .unwrap();
        assert_eq!(task2.filename, "test-archive (1).zip");

        // 3. Single-connection fallback when server does not support Range
        let task3 = mgr
            .add_download(AddDownloadRequest {
                url: format!("http://{}/single.bin", addr),
                filename: None,
                save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                category: None,
                segments_count: Some(8),
                speed_limit_bps: Some(0),
                headers: None,
                start_immediately: true,
            })
            .await
            .unwrap();
        assert!(!task3.accept_ranges);
        assert_eq!(task3.segments.len(), 1);

        let mut single_done = false;
        for _ in 0..100 {
            let cur = mgr.get_download(&task3.id).unwrap().unwrap();
            if cur.status == DownloadStatus::Completed {
                single_done = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(single_done, "Single-stream fallback download did not complete");
        assert_eq!(std::fs::read(&task3.file_path).unwrap(), payload);
    }

    #[tokio::test]
    async fn test_cold_restart_resume_and_sha256_integrity() {
        use sha2::{Digest, Sha256};

        // 4 MB deterministic payload
        let payload: Vec<u8> = (0..(4 * 1024 * 1024)).map(|i| ((i * 31) % 251) as u8).collect();
        let expected_sha256 = format!("{:x}", Sha256::digest(&payload));
        let state = Arc::new(payload.clone());

        let app = Router::new()
            .route("/big.bin", get(serve_file_range).head(serve_file_range))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let tmp_dir = tempfile::tempdir().unwrap();
        let db_path = tmp_dir.path().join("velodm_restart.db");

        // Phase A: Start 8-segment download with rate limit, pause mid-way, then DROP manager completely
        let task_id;
        let file_path;
        let bytes_before_restart;
        {
            let db1 = Database::open(&db_path).unwrap();
            let mgr1 = DownloadManager::new(db1).unwrap();
            let task = mgr1
                .add_download(AddDownloadRequest {
                    url: format!("http://{}/big.bin", addr),
                    filename: Some("big-restart.bin".to_string()),
                    save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                    category: None,
                    segments_count: Some(8),
                    speed_limit_bps: Some(1_000_000), // 1 MB/s -> ~4s total, so 600ms catches mid-download
                    headers: None,
                    start_immediately: true,
                })
                .await
                .unwrap();

            task_id = task.id.clone();
            file_path = task.file_path.clone();

            tokio::time::sleep(Duration::from_millis(600)).await;
            mgr1.pause_download(&task_id).await.unwrap();

            for _ in 0..40 {
                let cur = mgr1.get_download(&task_id).unwrap().unwrap();
                if cur.status == DownloadStatus::Paused {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let paused = mgr1.get_download(&task_id).unwrap().unwrap();
            assert_eq!(paused.status, DownloadStatus::Paused);
            assert!(
                paused.downloaded_bytes > 0 && paused.downloaded_bytes < paused.total_bytes,
                "Expected partial progress before restart, got {}/{}",
                paused.downloaded_bytes,
                paused.total_bytes
            );
            bytes_before_restart = paused.downloaded_bytes;
        } // mgr1 and db1 dropped here (simulating process exit!)

        // Phase B: Re-open SQLite from disk in a brand-new DownloadManager, verify offsets persisted, resume to completion
        let db2 = Database::open(&db_path).unwrap();
        let mgr2 = DownloadManager::new(db2).unwrap();
        let reloaded = mgr2.get_download(&task_id).unwrap().unwrap();
        assert_eq!(reloaded.status, DownloadStatus::Paused);
        assert_eq!(reloaded.downloaded_bytes, bytes_before_restart);
        assert_eq!(reloaded.segments.len(), 8);

        mgr2.set_task_speed_limit(&task_id, 0).await.unwrap();
        mgr2.resume_download(&task_id).await.unwrap();

        let mut completed = false;
        for _ in 0..120 {
            let cur = mgr2.get_download(&task_id).unwrap().unwrap();
            if cur.status == DownloadStatus::Completed {
                completed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(completed, "Resumed download after cold restart did not complete");

        let final_data = std::fs::read(&file_path).unwrap();
        let actual_sha256 = format!("{:x}", Sha256::digest(&final_data));
        assert_eq!(
            actual_sha256, expected_sha256,
            "SHA-256 mismatch after cold-restart resume!"
        );
    }

    #[tokio::test]
    async fn test_dynamic_work_stealing_and_refresh_url() {
        use sha2::{Digest, Sha256};

        // 4 MB payload
        let payload: Vec<u8> = (0..(4 * 1024 * 1024)).map(|i| ((i * 17) % 251) as u8).collect();
        let expected_sha256 = format!("{:x}", Sha256::digest(&payload));
        let state = Arc::new(payload.clone());

        // Route /slow-first delays Range requests starting at byte 0 so faster workers steal its remaining half!
        let slow_handler = |State(data): State<Arc<Vec<u8>>>, headers: HeaderMap| async move {
            if let Some(r) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
                if r.starts_with("bytes=0-") {
                    tokio::time::sleep(Duration::from_millis(350)).await;
                }
            }
            serve_file_range(State(data), headers).await
        };

        let expired_flag = Arc::new(AtomicBool::new(false));
        let expired_flag_c = expired_flag.clone();
        let state_exp = state.clone();
        let expirable_handler = move |headers: HeaderMap| {
            let flag = expired_flag_c.clone();
            let d = state_exp.clone();
            async move {
                if flag.load(Ordering::Relaxed) {
                    return Response::builder()
                        .status(StatusCode::FORBIDDEN)
                        .body(Body::from("Token expired"))
                        .unwrap();
                }
                serve_file_range(State(d), headers).await
            }
        };

        let app = Router::new()
            .route("/steal.bin", get(slow_handler).head(serve_file_range))
            .route("/expirable.bin", get(expirable_handler.clone()).head(expirable_handler))
            .route("/fresh.bin", get(serve_file_range).head(serve_file_range))
            .with_state(state);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let tmp_dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let mgr = DownloadManager::new(db).unwrap();

        // 1. Dynamic Work Stealing test (start with 2 segments, segment 0 is delayed -> worker 1 steals half of segment 0!)
        let task = mgr
            .add_download(AddDownloadRequest {
                url: format!("http://{}/steal.bin", addr),
                filename: Some("steal.bin".to_string()),
                save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                category: None,
                segments_count: Some(2),
                speed_limit_bps: Some(0),
                headers: None,
                start_immediately: true,
            })
            .await
            .unwrap();

        let mut completed = false;
        for _ in 0..120 {
            let cur = mgr.get_download(&task.id).unwrap().unwrap();
            if cur.status == DownloadStatus::Completed {
                assert!(
                    cur.segments.len() > 2,
                    "Expected dynamic work stealing to split slow segment (>2 segments), got {}",
                    cur.segments.len()
                );
                completed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(completed, "Work stealing download did not complete");
        let data = std::fs::read(&task.file_path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&data)), expected_sha256);

        // 2. Refresh Download Address test: start -> pause -> expire old URL (403) -> refresh to /fresh.bin -> resume -> SHA-256 match!
        let t2 = mgr
            .add_download(AddDownloadRequest {
                url: format!("http://{}/expirable.bin", addr),
                filename: Some("refreshed.bin".to_string()),
                save_dir: Some(tmp_dir.path().to_string_lossy().to_string()),
                category: None,
                segments_count: Some(4),
                speed_limit_bps: Some(1_000_000),
                headers: None,
                start_immediately: true,
            })
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(450)).await;
        mgr.pause_download(&t2.id).await.unwrap();
        for _ in 0..40 {
            if mgr.get_download(&t2.id).unwrap().unwrap().status == DownloadStatus::Paused {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        // Expire old URL (now returns 403)
        expired_flag.store(true, Ordering::Relaxed);
        mgr.set_task_speed_limit(&t2.id, 0).await.unwrap();

        // Refresh to /fresh.bin and resume
        let refreshed = mgr
            .refresh_download_url(
                &t2.id,
                &format!("http://{}/fresh.bin", addr),
                None,
                true,
            )
            .await
            .unwrap();
        assert!(refreshed.url.ends_with("/fresh.bin"));

        let mut t2_done = false;
        for _ in 0..120 {
            let cur = mgr.get_download(&t2.id).unwrap().unwrap();
            if cur.status == DownloadStatus::Completed {
                t2_done = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(t2_done, "Refreshed download did not complete");
        let data2 = std::fs::read(&t2.file_path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&data2)), expected_sha256);
    }
}
