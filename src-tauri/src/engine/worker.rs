use crate::db::Database;
use crate::engine::fs_utils::temp_part_path;
use crate::engine::limiter::RateLimiter;
use crate::engine::probe::build_header_map;
use crate::models::{DownloadStatus, DownloadTask, ProgressEvent, SegmentState};
use futures_util::StreamExt;
use reqwest::header::{HeaderValue, RANGE};
use reqwest::Client;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tokio::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

const MAX_RETRIES: u32 = 6;
const MIN_MULTI_SEGMENT_SIZE: u64 = 64 * 1024; // 64 KB
const MIN_STEAL_REMAINING_BYTES: u64 = 512 * 1024; // 512 KB minimum remaining to split
const MAX_DYNAMIC_SEGMENTS: usize = 32;

/// Compute initial segment layout for a task.
pub fn compute_segments(
    download_id: &str,
    total_bytes: u64,
    accept_ranges: bool,
    requested_segments: u32,
) -> Vec<SegmentState> {
    let count = if accept_ranges && total_bytes >= MIN_MULTI_SEGMENT_SIZE {
        requested_segments.clamp(1, 16)
    } else {
        1
    };

    if count == 1 || total_bytes == 0 {
        let end_byte = total_bytes.saturating_sub(1);
        return vec![SegmentState {
            id: 0,
            download_id: download_id.to_string(),
            segment_index: 0,
            start_byte: 0,
            end_byte,
            downloaded_bytes: 0,
            status: "pending".to_string(),
        }];
    }

    let chunk_size = total_bytes / (count as u64);
    let mut segments = Vec::with_capacity(count as usize);
    for i in 0..count {
        let start = (i as u64) * chunk_size;
        let end = if i == count - 1 {
            total_bytes - 1
        } else {
            ((i as u64) + 1) * chunk_size - 1
        };
        segments.push(SegmentState {
            id: 0,
            download_id: download_id.to_string(),
            segment_index: i,
            start_byte: start,
            end_byte: end,
            downloaded_bytes: 0,
            status: "pending".to_string(),
        });
    }
    segments
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Completed,
    Paused,
    Cancelled,
    Failed,
}

/// Shared live metrics per segment while a download is running.
/// `end_byte` is atomic so idle workers can steal the remaining half of a slow segment safely.
struct LiveSegment {
    index: u32,
    start_byte: u64,
    end_byte: AtomicU64,
    downloaded: AtomicU64,
    status: Mutex<String>,
}

impl LiveSegment {
    fn snapshot(&self, download_id: &str) -> SegmentState {
        SegmentState {
            id: self.index as i64,
            download_id: download_id.to_string(),
            segment_index: self.index,
            start_byte: self.start_byte,
            end_byte: self.end_byte.load(Ordering::Acquire),
            downloaded_bytes: self.downloaded.load(Ordering::Acquire),
            status: self
                .status
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "active".to_string()),
        }
    }
}

type LiveSegmentList = Arc<Mutex<Vec<Arc<LiveSegment>>>>;

fn snapshot_all_segments(list: &LiveSegmentList, download_id: &str) -> Vec<SegmentState> {
    let guard = list.lock().unwrap_or_else(|e| e.into_inner());
    guard.iter().map(|s| s.snapshot(download_id)).collect()
}

/// Work Stealing: when a worker finishes its segment, find the active segment with the largest
/// remaining byte range (>= 512 KB), split it in half atomically, persist to SQLite, and return
/// the newly created upper half for the idle worker to download immediately.
fn try_steal_segment(
    list: &LiveSegmentList,
    db: &Database,
    download_id: &str,
) -> Option<Arc<LiveSegment>> {
    let (new_seg, snap) = {
        let mut guard = list.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_DYNAMIC_SEGMENTS {
            return None;
        }

        let mut best_idx: Option<usize> = None;
        let mut best_remaining: u64 = 0;

        for (i, seg) in guard.iter().enumerate() {
            let st = seg
                .status
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            if st != "active" {
                continue;
            }
            let end = seg.end_byte.load(Ordering::Acquire);
            let done = seg.downloaded.load(Ordering::Acquire);
            let cursor = seg.start_byte.saturating_add(done);
            let remaining = end.saturating_add(1).saturating_sub(cursor);
            if remaining >= MIN_STEAL_REMAINING_BYTES && remaining > best_remaining {
                best_remaining = remaining;
                best_idx = Some(i);
            }
        }

        let victim_idx = best_idx?;
        let victim = &guard[victim_idx];
        let old_end = victim.end_byte.load(Ordering::Acquire);
        let done = victim.downloaded.load(Ordering::Acquire);
        let cursor = victim.start_byte.saturating_add(done);
        let remaining = old_end.saturating_add(1).saturating_sub(cursor);
        if remaining < MIN_STEAL_REMAINING_BYTES {
            return None;
        }

        let half = remaining / 2;
        let new_victim_end = cursor + half - 1;
        let new_start = new_victim_end + 1;
        if new_start > old_end {
            return None;
        }

        // Atomically shrink victim's upper bound
        victim.end_byte.store(new_victim_end, Ordering::SeqCst);

        let next_index = guard.len() as u32;
        let stolen = Arc::new(LiveSegment {
            index: next_index,
            start_byte: new_start,
            end_byte: AtomicU64::new(old_end),
            downloaded: AtomicU64::new(0),
            status: Mutex::new("active".to_string()),
        });
        guard.push(stolen.clone());

        let snap: Vec<SegmentState> = guard.iter().map(|s| s.snapshot(download_id)).collect();
        (stolen, snap)
    };

    let _ = db.replace_segments(download_id, &snap);
    let _ = db.update_download_segments_count(download_id, snap.len() as u32);
    Some(new_seg)
}

/// Execute a download task (new or resumed) until completion, pause, cancel, or fatal error.
pub async fn run_download_task(
    client: Client,
    db: Database,
    task: DownloadTask,
    global_limiter: RateLimiter,
    task_limiter: RateLimiter,
    cancel_token: CancellationToken,
    pause_flag: Arc<std::sync::atomic::AtomicBool>,
    progress_tx: broadcast::Sender<ProgressEvent>,
) -> (StopReason, Option<String>) {
    let final_path = Path::new(&task.file_path);
    if let Some(parent) = final_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            return (
                StopReason::Failed,
                Some(format!("Failed to create directory: {}", e)),
            );
        }
    }

    let part_path = temp_part_path(final_path);

    let file_init = OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .open(&part_path)
        .await;

    let staging_file = match file_init {
        Ok(f) => f,
        Err(e) => {
            return (
                StopReason::Failed,
                Some(format!("Failed to open staging file: {}", e)),
            );
        }
    };

    if task.total_bytes > 0 {
        if let Ok(meta) = staging_file.metadata().await {
            if meta.len() < task.total_bytes {
                if let Err(e) = staging_file.set_len(task.total_bytes).await {
                    return (
                        StopReason::Failed,
                        Some(format!("Failed to pre-allocate disk space: {}", e)),
                    );
                }
            }
        }
    }
    drop(staging_file);

    // Prepare segments
    let mut segments = if task.segments.is_empty() {
        let computed = compute_segments(
            &task.id,
            task.total_bytes,
            task.accept_ranges,
            task.segments_count,
        );
        let _ = db.replace_segments(&task.id, &computed);
        computed
    } else {
        task.segments.clone()
    };

    if !task.accept_ranges && segments.len() == 1 && segments[0].downloaded_bytes > 0 {
        segments[0].downloaded_bytes = 0;
        segments[0].status = "pending".to_string();
        let _ = db.update_segment_progress(&task.id, 0, 0, "pending");
    }

    let initial_live: Vec<Arc<LiveSegment>> = segments
        .iter()
        .map(|s| {
            Arc::new(LiveSegment {
                index: s.segment_index,
                start_byte: s.start_byte,
                end_byte: AtomicU64::new(s.end_byte),
                downloaded: AtomicU64::new(s.downloaded_bytes),
                status: Mutex::new(s.status.clone()),
            })
        })
        .collect();

    let live_segments: LiveSegmentList = Arc::new(Mutex::new(initial_live.clone()));
    let total_bytes_atomic = Arc::new(AtomicU64::new(task.total_bytes));
    let _ = db.update_download_status(&task.id, DownloadStatus::Downloading, None, None);

    // Spawn progress reporter & periodic SQLite checkpoint task
    let reporter_cancel = CancellationToken::new();
    let reporter_handle = {
        let r_cancel = reporter_cancel.clone();
        let live_segs = live_segments.clone();
        let db_clone = db.clone();
        let tx = progress_tx.clone();
        let download_id = task.id.clone();
        let total_atomic = total_bytes_atomic.clone();

        tokio::spawn(async move {
            let mut last_bytes: u64 = snapshot_all_segments(&live_segs, &download_id)
                .iter()
                .map(|s| s.downloaded_bytes)
                .sum();
            let mut last_time = Instant::now();
            let mut last_db_sync = Instant::now();
            let mut smoothed_speed: f64 = 0.0;

            loop {
                tokio::select! {
                    _ = r_cancel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_millis(250)) => {}
                }

                let now = Instant::now();
                let dt = now.duration_since(last_time).as_secs_f64().max(0.05);
                let seg_snapshots = snapshot_all_segments(&live_segs, &download_id);
                let current_bytes: u64 = seg_snapshots.iter().map(|s| s.downloaded_bytes).sum();
                let delta = current_bytes.saturating_sub(last_bytes);
                let inst_speed = (delta as f64) / dt;
                smoothed_speed = if smoothed_speed == 0.0 {
                    inst_speed
                } else {
                    smoothed_speed * 0.65 + inst_speed * 0.35
                };
                last_bytes = current_bytes;
                last_time = now;

                let speed_bps = smoothed_speed as u64;
                let total = total_atomic.load(Ordering::Relaxed);
                let eta_seconds = if total > 0 && current_bytes < total && speed_bps > 0 {
                    Some((total - current_bytes) / speed_bps)
                } else {
                    None
                };

                if now.duration_since(last_db_sync) >= Duration::from_secs(1) {
                    let _ = db_clone.update_download_progress(&download_id, current_bytes, total);
                    let _ = db_clone.replace_segments(&download_id, &seg_snapshots);
                    last_db_sync = now;
                }

                let _ = tx.send(ProgressEvent {
                    download_id: download_id.clone(),
                    status: DownloadStatus::Downloading,
                    total_bytes: total,
                    downloaded_bytes: current_bytes,
                    speed_bps,
                    eta_seconds,
                    segments: seg_snapshots,
                    error_message: None,
                });
            }
        })
    };

    // Spawn one worker per initial segment; each worker steals half of the largest active segment upon finishing
    let mut handles = Vec::with_capacity(initial_live.len());
    let use_range = task.accept_ranges && task.total_bytes > 0;

    for initial_seg in initial_live {
        let seg_list = live_segments.clone();
        let db_c = db.clone();
        let download_id_c = task.id.clone();
        let client_c = client.clone();
        let url_c = task.url.clone();
        let headers_c = task.headers.clone();
        let part_path_c = part_path.clone();
        let g_lim = global_limiter.clone();
        let t_lim = task_limiter.clone();
        let token = cancel_token.clone();
        let total_atomic = total_bytes_atomic.clone();

        let handle = tokio::spawn(async move {
            let mut current_seg = initial_seg;
            loop {
                download_segment_worker(
                    &client_c,
                    &url_c,
                    &headers_c,
                    &part_path_c,
                    &current_seg,
                    use_range,
                    &total_atomic,
                    &g_lim,
                    &t_lim,
                    &token,
                )
                .await?;

                if !use_range || token.is_cancelled() {
                    return Ok(());
                }

                // Dynamic Work Stealing: try to split the largest remaining active segment
                match try_steal_segment(&seg_list, &db_c, &download_id_c) {
                    Some(stolen) => {
                        current_seg = stolen;
                    }
                    None => return Ok(()),
                }
            }
        });
        handles.push(handle);
    }

    let mut first_error: Option<String> = None;
    for h in handles {
        match h.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if first_error.is_none() && !cancel_token.is_cancelled() {
                    first_error = Some(e);
                    cancel_token.cancel();
                }
            }
            Err(join_err) => {
                if first_error.is_none() && !cancel_token.is_cancelled() {
                    first_error = Some(format!("Worker panicked: {}", join_err));
                    cancel_token.cancel();
                }
            }
        }
    }

    reporter_cancel.cancel();
    let _ = reporter_handle.await;

    let final_snaps = snapshot_all_segments(&live_segments, &task.id);
    let final_downloaded: u64 = final_snaps.iter().map(|s| s.downloaded_bytes).sum();
    let final_total = total_bytes_atomic.load(Ordering::Relaxed);
    let _ = db.update_download_progress(&task.id, final_downloaded, final_total);

    let is_paused = pause_flag.load(Ordering::Relaxed);

    if cancel_token.is_cancelled() && first_error.is_none() {
        let status_label = if is_paused { "paused" } else { "cancelled" };
        let seg_snapshots =
            persist_and_snapshot(&db, &task.id, &live_segments, Some(status_label));
        if is_paused {
            let _ = db.update_download_status(&task.id, DownloadStatus::Paused, None, None);
            let _ = progress_tx.send(ProgressEvent {
                download_id: task.id.clone(),
                status: DownloadStatus::Paused,
                total_bytes: final_total,
                downloaded_bytes: final_downloaded,
                speed_bps: 0,
                eta_seconds: None,
                segments: seg_snapshots,
                error_message: None,
            });
            return (StopReason::Paused, None);
        } else {
            let _ = tokio::fs::remove_file(&part_path).await;
            let _ = db.update_download_status(&task.id, DownloadStatus::Cancelled, None, None);
            let _ = progress_tx.send(ProgressEvent {
                download_id: task.id.clone(),
                status: DownloadStatus::Cancelled,
                total_bytes: final_total,
                downloaded_bytes: final_downloaded,
                speed_bps: 0,
                eta_seconds: None,
                segments: seg_snapshots,
                error_message: None,
            });
            return (StopReason::Cancelled, None);
        }
    }

    if let Some(err) = first_error {
        let seg_snapshots = persist_and_snapshot(&db, &task.id, &live_segments, None);
        let _ = db.update_download_status(&task.id, DownloadStatus::Error, Some(&err), None);
        let _ = progress_tx.send(ProgressEvent {
            download_id: task.id.clone(),
            status: DownloadStatus::Error,
            total_bytes: final_total,
            downloaded_bytes: final_downloaded,
            speed_bps: 0,
            eta_seconds: None,
            segments: seg_snapshots,
            error_message: Some(err.clone()),
        });
        return (StopReason::Failed, Some(err));
    }

    let _ = db.update_download_status(&task.id, DownloadStatus::Merging, None, None);
    if final_total > 0 && final_downloaded < final_total {
        let msg = format!(
            "Incomplete download: expected {} bytes, got {} bytes",
            final_total, final_downloaded
        );
        let seg_snapshots = persist_and_snapshot(&db, &task.id, &live_segments, None);
        let _ = db.update_download_status(&task.id, DownloadStatus::Error, Some(&msg), None);
        let _ = progress_tx.send(ProgressEvent {
            download_id: task.id.clone(),
            status: DownloadStatus::Error,
            total_bytes: final_total,
            downloaded_bytes: final_downloaded,
            speed_bps: 0,
            eta_seconds: None,
            segments: seg_snapshots,
            error_message: Some(msg.clone()),
        });
        return (StopReason::Failed, Some(msg));
    }

    if final_path.exists() {
        let _ = tokio::fs::remove_file(final_path).await;
    }
    if let Err(e) = tokio::fs::rename(&part_path, final_path).await {
        let msg = format!("Failed to finalize file: {}", e);
        let seg_snapshots = persist_and_snapshot(&db, &task.id, &live_segments, None);
        let _ = db.update_download_status(&task.id, DownloadStatus::Error, Some(&msg), None);
        let _ = progress_tx.send(ProgressEvent {
            download_id: task.id.clone(),
            status: DownloadStatus::Error,
            total_bytes: final_total,
            downloaded_bytes: final_downloaded,
            speed_bps: 0,
            eta_seconds: None,
            segments: seg_snapshots,
            error_message: Some(msg.clone()),
        });
        return (StopReason::Failed, Some(msg));
    }

    let now_ts = chrono::Utc::now().timestamp();
    let effective_total = if final_total == 0 {
        final_downloaded
    } else {
        final_total
    };
    let _ = db.update_download_progress(&task.id, final_downloaded, effective_total);
    let seg_snapshots = persist_and_snapshot(&db, &task.id, &live_segments, Some("completed"));
    let _ = db.update_download_status(&task.id, DownloadStatus::Completed, None, Some(now_ts));
    let _ = progress_tx.send(ProgressEvent {
        download_id: task.id.clone(),
        status: DownloadStatus::Completed,
        total_bytes: effective_total,
        downloaded_bytes: final_downloaded,
        speed_bps: 0,
        eta_seconds: Some(0),
        segments: seg_snapshots,
        error_message: None,
    });

    (StopReason::Completed, None)
}

fn persist_and_snapshot(
    db: &Database,
    download_id: &str,
    live_segments: &LiveSegmentList,
    override_active_status: Option<&str>,
) -> Vec<SegmentState> {
    let mut snaps = snapshot_all_segments(live_segments, download_id);
    if let Some(ov) = override_active_status {
        for s in &mut snaps {
            if s.status != "completed" {
                s.status = ov.to_string();
            }
        }
    }
    let _ = db.replace_segments(download_id, &snaps);
    let _ = db.update_download_segments_count(download_id, snaps.len() as u32);
    snaps
}

#[allow(clippy::too_many_arguments)]
async fn download_segment_worker(
    client: &Client,
    url: &str,
    headers: &crate::models::DownloadHeaders,
    part_path: &Path,
    seg: &LiveSegment,
    use_range: bool,
    total_atomic: &AtomicU64,
    global_limiter: &RateLimiter,
    task_limiter: &RateLimiter,
    cancel_token: &CancellationToken,
) -> Result<(), String> {
    let current_target_len = || -> u64 {
        if use_range {
            let end = seg.end_byte.load(Ordering::Acquire);
            end.saturating_sub(seg.start_byte).saturating_add(1)
        } else {
            0
        }
    };

    if use_range && seg.downloaded.load(Ordering::Acquire) >= current_target_len() {
        if let Ok(mut st) = seg.status.lock() {
            *st = "completed".to_string();
        }
        return Ok(());
    }

    let mut file = OpenOptions::new()
        .write(true)
        .open(part_path)
        .await
        .map_err(|e| format!("Segment {} failed to open file: {}", seg.index, e))?;

    let mut attempt: u32 = 0;

    loop {
        if cancel_token.is_cancelled() {
            return Ok(());
        }

        if let Ok(mut st) = seg.status.lock() {
            *st = "active".to_string();
        }

        let already_done = seg.downloaded.load(Ordering::Acquire);
        let target_len_now = current_target_len();
        if use_range && already_done >= target_len_now {
            if let Ok(mut st) = seg.status.lock() {
                *st = "completed".to_string();
            }
            return Ok(());
        }

        let start_offset = seg.start_byte + already_done;
        let end_now = seg.end_byte.load(Ordering::Acquire);
        let mut req_headers = build_header_map(headers);
        if use_range {
            let range_val = format!("bytes={}-{}", start_offset, end_now);
            if let Ok(hv) = HeaderValue::from_str(&range_val) {
                req_headers.insert(RANGE, hv);
            }
        }

        let send_fut = client.get(url).headers(req_headers).send();
        let resp_res = tokio::select! {
            _ = cancel_token.cancelled() => return Ok(()),
            r = send_fut => r,
        };

        let resp = match resp_res {
            Ok(r) => r,
            Err(e) => {
                attempt += 1;
                if attempt > MAX_RETRIES {
                    if let Ok(mut st) = seg.status.lock() {
                        *st = "error".to_string();
                    }
                    return Err(format!(
                        "Segment {} network error after retries: {}",
                        seg.index, e
                    ));
                }
                let backoff = Duration::from_millis(500 * (1u64 << (attempt - 1).min(4)));
                tokio::select! {
                    _ = cancel_token.cancelled() => return Ok(()),
                    _ = tokio::time::sleep(backoff) => continue,
                }
            }
        };

        let status = resp.status();
        if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
            attempt += 1;
            if attempt > MAX_RETRIES || (status.is_client_error() && status.as_u16() != 429) {
                if let Ok(mut st) = seg.status.lock() {
                    *st = "error".to_string();
                }
                return Err(format!("Segment {} HTTP {}", seg.index, status));
            }
            let backoff = Duration::from_millis(500 * (1u64 << (attempt - 1).min(4)));
            tokio::select! {
                _ = cancel_token.cancelled() => return Ok(()),
                _ = tokio::time::sleep(backoff) => continue,
            }
        }

        if !use_range {
            if let Some(cl) = resp.content_length() {
                if total_atomic.load(Ordering::Relaxed) == 0 {
                    total_atomic.store(cl, Ordering::Relaxed);
                }
            }
        }

        file.seek(std::io::SeekFrom::Start(start_offset))
            .await
            .map_err(|e| format!("Segment {} seek error: {}", seg.index, e))?;

        let mut stream = resp.bytes_stream();
        let mut stream_failed = false;
        let mut last_err = String::new();

        loop {
            let chunk_opt = tokio::select! {
                _ = cancel_token.cancelled() => {
                    let _ = file.flush().await;
                    return Ok(());
                }
                item = stream.next() => item,
            };

            match chunk_opt {
                Some(Ok(bytes)) => {
                    let len = bytes.len();
                    if len == 0 {
                        continue;
                    }
                    global_limiter.acquire(len).await;
                    task_limiter.acquire(len).await;

                    // Dynamically re-check end_byte in case another worker stole the tail
                    let (to_write, reached_end) = if use_range {
                        let tlen = current_target_len();
                        let done_now = seg.downloaded.load(Ordering::Acquire);
                        let remaining = tlen.saturating_sub(done_now) as usize;
                        if remaining == 0 {
                            break;
                        }
                        let w = len.min(remaining);
                        (w, done_now + (w as u64) >= tlen)
                    } else {
                        (len, false)
                    };

                    file.write_all(&bytes[..to_write])
                        .await
                        .map_err(|e| format!("Segment {} disk write error: {}", seg.index, e))?;

                    seg.downloaded.fetch_add(to_write as u64, Ordering::SeqCst);
                    attempt = 0;

                    if reached_end {
                        break;
                    }
                }
                Some(Err(e)) => {
                    stream_failed = true;
                    last_err = format!("Segment {} stream interrupted: {}", seg.index, e);
                    break;
                }
                None => {
                    break;
                }
            }
        }

        let _ = file.flush().await;

        if stream_failed {
            attempt += 1;
            if attempt > MAX_RETRIES {
                if let Ok(mut st) = seg.status.lock() {
                    *st = "error".to_string();
                }
                return Err(last_err);
            }
            let backoff = Duration::from_millis(500 * (1u64 << (attempt - 1).min(4)));
            tokio::select! {
                _ = cancel_token.cancelled() => return Ok(()),
                _ = tokio::time::sleep(backoff) => continue,
            }
        }

        let final_target = current_target_len();
        if use_range && seg.downloaded.load(Ordering::Acquire) < final_target {
            attempt += 1;
            if attempt > MAX_RETRIES {
                if let Ok(mut st) = seg.status.lock() {
                    *st = "error".to_string();
                }
                return Err(format!(
                    "Segment {} ended early ({}/{})",
                    seg.index,
                    seg.downloaded.load(Ordering::Acquire),
                    final_target
                ));
            }
            let backoff = Duration::from_millis(500 * (1u64 << (attempt - 1).min(4)));
            tokio::select! {
                _ = cancel_token.cancelled() => return Ok(()),
                _ = tokio::time::sleep(backoff) => continue,
            }
        }

        if let Ok(mut st) = seg.status.lock() {
            *st = "completed".to_string();
        }
        return Ok(());
    }
}
