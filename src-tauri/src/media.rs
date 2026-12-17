use crate::engine::fs_utils::{resolve_target_dir, sanitize_filename};
use crate::engine::DownloadManager;
use crate::models::{
    Category, DownloadHeaders, DownloadStatus, DownloadTask, MediaFormat, MediaInfo, PlaylistEntry,
    ProgressEvent, SegmentState,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidecarStatus {
    pub yt_dlp_found: bool,
    pub yt_dlp_path: Option<String>,
    pub ffmpeg_found: bool,
    pub ffmpeg_path: Option<String>,
}

/// Locate a sidecar executable (e.g. "yt-dlp" or "ffmpeg") strictly from `current_exe()` directory first,
/// with dev-mode fallback and PATH fallback.
pub fn find_sidecar(base_name: &str) -> Option<PathBuf> {
    let triple_name = format!("{}-x86_64-pc-windows-msvc.exe", base_name);
    let plain_name = format!("{}.exe", base_name);

    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(&plain_name));
            candidates.push(dir.join(&triple_name));
            candidates.push(dir.join("binaries").join(&plain_name));
            candidates.push(dir.join("binaries").join(&triple_name));
            if let Some(parent1) = dir.parent() {
                if let Some(parent2) = parent1.parent() {
                    candidates.push(parent2.join("binaries").join(&triple_name));
                    candidates.push(parent2.join("binaries").join(&plain_name));
                }
            }
        }
    }

    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join(&plain_name);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    None
}

pub fn check_sidecars() -> SidecarStatus {
    let yt = find_sidecar("yt-dlp");
    let ff = find_sidecar("ffmpeg");
    SidecarStatus {
        yt_dlp_found: yt.is_some(),
        yt_dlp_path: yt.map(|p| p.to_string_lossy().to_string()),
        ffmpeg_found: ff.is_some(),
        ffmpeg_path: ff.map(|p| p.to_string_lossy().to_string()),
    }
}

fn is_youtube_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("youtube.com/")
        || lower.contains("youtu.be/")
        || lower.contains("music.youtube.com/")
}

fn is_playlist_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("/playlist?") || lower.contains("&list=") || lower.contains("?list=")
}

fn has_node_runtime() -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if dir.join("node.exe").is_file() || dir.join("node").is_file() {
                return true;
            }
        }
    }
    false
}

/// RAII temporary Netscape cookies file for yt-dlp (`--cookies`), auto-deleted on drop.
struct TempCookieFile {
    path: PathBuf,
}

impl TempCookieFile {
    fn from_header(url: &str, cookie_header: &str) -> Option<Self> {
        let parsed = url::Url::parse(url).ok()?;
        let host = parsed.host_str()?;
        let parts: Vec<&str> = host.split('.').collect();
        let root_domain = if parts.len() >= 2 {
            format!(".{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
        } else {
            host.to_string()
        };

        let mut content = String::from("# Netscape HTTP Cookie File\n");
        let mut count = 0usize;
        for pair in cookie_header.split(';') {
            let trimmed = pair.trim();
            if let Some((name, value)) = trimmed.split_once('=') {
                let n = name.trim();
                let v = value.trim();
                if !n.is_empty() {
                    content.push_str(&format!(
                        "{}\tTRUE\t/\tTRUE\t2147483647\t{}\t{}\n",
                        root_domain, n, v
                    ));
                    count += 1;
                }
            }
        }
        if count == 0 {
            return None;
        }

        let file_path = std::env::temp_dir()
            .join(format!("velodm_cookies_{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&file_path, content).ok()?;
        Some(Self { path: file_path })
    }
}

impl Drop for TempCookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn apply_ytdlp_options(
    cmd: &mut Command,
    url: &str,
    headers: Option<&DownloadHeaders>,
    use_cookies: bool,
) -> Option<TempCookieFile> {
    let is_yt = is_youtube_url(url);
    if is_yt && has_node_runtime() {
        cmd.args(["--js-runtimes", "node"]);
    }

    let mut cookie_guard = None;
    if let Some(h) = headers {
        if use_cookies {
            if let Some(ref cookie) = h.cookie {
                if !cookie.trim().is_empty() {
                    if let Some(tmp) = TempCookieFile::from_header(url, cookie) {
                        cmd.args(["--cookies", &tmp.path.to_string_lossy()]);
                        cookie_guard = Some(tmp);
                    }
                }
            }
        }
        if !is_yt {
            if let Some(ref ua) = h.user_agent {
                if !ua.trim().is_empty() {
                    cmd.args(["--user-agent", ua]);
                }
            }
            if let Some(ref referer) = h.referer {
                if !referer.trim().is_empty() {
                    cmd.args(["--referer", referer]);
                }
            }
        }
        for (k, v) in &h.custom {
            if !k.eq_ignore_ascii_case("cookie") && !k.starts_with("__velo_media_") {
                cmd.args(["--add-header", &format!("{}: {}", k, v)]);
            }
        }
    }
    cookie_guard
}

#[cfg(target_os = "windows")]
fn configure_no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(target_os = "windows"))]
fn configure_no_window(_cmd: &mut Command) {}

fn configure_ytdlp_env(cmd: &mut Command) {
    cmd.env("PYTHONUTF8", "1");
    cmd.env("PYTHONIOENCODING", "utf-8");
}

async fn run_ytdlp_probe(
    ytdlp: &Path,
    url: &str,
    headers: Option<&DownloadHeaders>,
    use_cookies: bool,
    flat_playlist: bool,
) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(ytdlp);
    configure_no_window(&mut cmd);
    configure_ytdlp_env(&mut cmd);
    if flat_playlist {
        cmd.args([
            "--dump-single-json",
            "--flat-playlist",
            "--no-warnings",
            "--skip-download",
        ]);
    } else {
        cmd.args([
            "--dump-single-json",
            "--no-playlist",
            "--no-warnings",
            "--skip-download",
        ]);
    }
    let _cookie_guard = apply_ytdlp_options(&mut cmd, url, headers, use_cookies);
    cmd.arg(url);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("yt-dlp çalıştırılamadı: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp hatası: {}", stderr.trim()));
    }
    Ok(output.stdout)
}

/// Query available formats, metadata, or playlist entries for a video/stream URL using yt-dlp.
pub async fn probe_media(url: &str, headers: Option<DownloadHeaders>) -> Result<MediaInfo, String> {
    let ytdlp = find_sidecar("yt-dlp").ok_or_else(|| {
        "yt-dlp.exe bulunamadı. Lütfen scripts/setup-sidecars.ps1 scriptini çalıştırın.".to_string()
    })?;

    let has_cookies = headers
        .as_ref()
        .and_then(|h| h.cookie.as_deref())
        .map(|c| !c.trim().is_empty())
        .unwrap_or(false);

    let flat_playlist = is_playlist_url(url);

    let stdout = match run_ytdlp_probe(&ytdlp, url, headers.as_ref(), has_cookies, flat_playlist)
        .await
    {
        Ok(out) => out,
        Err(first_err) if has_cookies => {
            match run_ytdlp_probe(&ytdlp, url, headers.as_ref(), false, flat_playlist).await {
                Ok(out) => out,
                Err(_) => return Err(first_err),
            }
        }
        Err(e) => return Err(e),
    };

    let json: serde_json::Value = serde_json::from_slice(&stdout)
        .map_err(|e| format!("yt-dlp JSON çıktısı ayrıştırılamadı: {}", e))?;

    let title = json
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("video")
        .to_string();
    let uploader = json
        .get("uploader")
        .or_else(|| json.get("channel"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let duration = json.get("duration").and_then(|v| v.as_f64());
    let thumbnail = json
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // Check if playlist entries were returned
    let mut playlist_entries = Vec::new();
    if let Some(entries) = json.get("entries").and_then(|v| v.as_array()) {
        for e in entries {
            let Some(eid) = e.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let eurl = e
                .get("url")
                .or_else(|| e.get("webpage_url"))
                .and_then(|v| v.as_str())
                .map(|s| {
                    if s.starts_with("http://") || s.starts_with("https://") {
                        s.to_string()
                    } else {
                        format!("https://www.youtube.com/watch?v={}", s)
                    }
                })
                .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={}", eid));
            let etitle = e
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(eid)
                .to_string();
            let edur = e.get("duration").and_then(|v| v.as_f64());
            playlist_entries.push(PlaylistEntry {
                id: eid.to_string(),
                url: eurl,
                title: etitle,
                duration: edur,
            });
        }
    }

    if !playlist_entries.is_empty() {
        return Ok(MediaInfo {
            url: url.to_string(),
            title,
            uploader,
            duration,
            thumbnail,
            formats: Vec::new(),
            is_playlist: true,
            playlist_entries,
        });
    }

    let mut formats = Vec::new();
    if let Some(arr) = json.get("formats").and_then(|v| v.as_array()) {
        for f in arr {
            let format_id = match f.get("format_id").and_then(|v| v.as_str()) {
                Some(id) => id.to_string(),
                None => continue,
            };
            let ext = f
                .get("ext")
                .and_then(|v| v.as_str())
                .unwrap_or("mp4")
                .to_string();
            let vcodec = f
                .get("vcodec")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let acodec = f
                .get("acodec")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let is_audio_only = vcodec.as_deref() == Some("none")
                || f.get("resolution").and_then(|v| v.as_str()) == Some("audio only");

            if ext == "mhtml" || ext == "jpg" || ext == "png" {
                continue;
            }

            let height = f.get("height").and_then(|v| v.as_u64());
            let resolution = if is_audio_only {
                "Sadece Ses".to_string()
            } else if let Some(h) = height {
                if h >= 2160 {
                    format!("4K ({}p)", h)
                } else if h >= 1440 {
                    format!("2K ({}p)", h)
                } else {
                    format!("{}p", h)
                }
            } else {
                f.get("resolution")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Bilinmiyor")
                    .to_string()
            };

            let filesize = f
                .get("filesize")
                .and_then(|v| v.as_u64())
                .or_else(|| f.get("filesize_approx").and_then(|v| v.as_u64()));

            formats.push(MediaFormat {
                format_id,
                ext,
                resolution,
                fps: f.get("fps").and_then(|v| v.as_f64()),
                vcodec,
                acodec,
                filesize,
                tbr: f.get("tbr").and_then(|v| v.as_f64()),
                format_note: f
                    .get("format_note")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                is_audio_only,
            });
        }
    }

    formats.reverse();

    Ok(MediaInfo {
        url: url.to_string(),
        title,
        uploader,
        duration,
        thumbnail,
        formats,
        is_playlist: false,
        playlist_entries: Vec::new(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadMediaRequest {
    pub url: String,
    pub format_id: Option<String>,
    pub audio_only: bool,
    pub audio_format: Option<String>, // "mp3" | "m4a"
    pub title: Option<String>,
    pub save_dir: Option<String>,
    pub headers: Option<DownloadHeaders>,
    #[serde(default)]
    pub subtitles: Option<String>, // "none" | "srt" | "embed"
}

fn format_expr_from_id(format_id: Option<&str>) -> String {
    match format_id {
        Some("1080p") => "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best".to_string(),
        Some("720p") => "bestvideo[height<=720]+bestaudio/best[height<=720]/best".to_string(),
        Some(fid) if !fid.is_empty() && fid != "best" => format!("{}+bestaudio/best", fid),
        _ => "bestvideo+bestaudio/best".to_string(),
    }
}

/// Start a new yt-dlp + ffmpeg download task (persisted in SQLite, supports pause/resume via `--continue`).
pub async fn start_media_download(
    mgr: DownloadManager,
    req: DownloadMediaRequest,
) -> Result<DownloadTask, String> {
    let _ = find_sidecar("yt-dlp").ok_or_else(|| {
        "yt-dlp.exe bulunamadı. Lütfen scripts/setup-sidecars.ps1 scriptini çalıştırın.".to_string()
    })?;

    let settings = mgr.get_settings().await;
    let category = if req.audio_only {
        Category::Music
    } else {
        Category::Videos
    };

    let target_dir = match req.save_dir.filter(|d| !d.trim().is_empty()) {
        Some(d) => PathBuf::from(d),
        None => resolve_target_dir(
            &settings.default_download_dir,
            category,
            settings.auto_categorize,
        ),
    };
    std::fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Hedef klasör oluşturulamadı: {}", e))?;

    let ext = if req.audio_only {
        req.audio_format.clone().unwrap_or_else(|| "mp3".to_string())
    } else {
        "mp4".to_string()
    };

    let safe_title = sanitize_filename(req.title.as_deref().unwrap_or("media"));
    let filename = format!("{}.{}", safe_title, ext);
    let final_path = target_dir.join(&filename);
    let id = uuid::Uuid::new_v4().to_string();

    let mut headers = req.headers.clone().unwrap_or_default();
    headers.custom.insert(
        "__velo_media_format_id".to_string(),
        req.format_id.clone().unwrap_or_else(|| "best".to_string()),
    );
    headers.custom.insert(
        "__velo_media_audio_only".to_string(),
        if req.audio_only { "1" } else { "0" }.to_string(),
    );
    headers.custom.insert(
        "__velo_media_audio_format".to_string(),
        req.audio_format.clone().unwrap_or_else(|| "mp3".to_string()),
    );
    headers.custom.insert(
        "__velo_media_subtitles".to_string(),
        req.subtitles.clone().unwrap_or_else(|| "none".to_string()),
    );

    let seg = SegmentState {
        id: 0,
        download_id: id.clone(),
        segment_index: 0,
        start_byte: 0,
        end_byte: 0,
        downloaded_bytes: 0,
        status: "active".to_string(),
    };

    let task = DownloadTask {
        id: id.clone(),
        url: req.url.clone(),
        filename: filename.clone(),
        save_dir: target_dir.to_string_lossy().to_string(),
        file_path: final_path.to_string_lossy().to_string(),
        category,
        status: DownloadStatus::Downloading,
        total_bytes: 0,
        downloaded_bytes: 0,
        speed_bps: 0,
        eta_seconds: None,
        segments_count: 1,
        accept_ranges: true,
        etag: None,
        mime_type: Some(if req.audio_only {
            "audio/mpeg".to_string()
        } else {
            "video/mp4".to_string()
        }),
        headers,
        speed_limit_bps: 0,
        error_message: None,
        is_media_task: true,
        created_at: chrono::Utc::now().timestamp(),
        completed_at: None,
        segments: vec![seg],
    };

    mgr.db.insert_download(&task).map_err(|e| e.to_string())?;
    spawn_media_runner(mgr, task.clone()).await?;
    Ok(task)
}

/// Spawn (or resume with `--continue`) a persisted yt-dlp media download task.
pub async fn spawn_media_runner(mgr: DownloadManager, task: DownloadTask) -> Result<(), String> {
    let ytdlp = find_sidecar("yt-dlp").ok_or_else(|| {
        "yt-dlp.exe bulunamadı. Lütfen scripts/setup-sidecars.ps1 scriptini çalıştırın.".to_string()
    })?;
    let ffmpeg = find_sidecar("ffmpeg");

    let cancel_token = CancellationToken::new();
    let pause_flag = Arc::new(AtomicBool::new(false));
    if !mgr
        .register_external_handle(&task.id, cancel_token.clone(), pause_flag.clone())
        .await
    {
        return Ok(()); // already running
    }

    let format_id = task.headers.custom.get("__velo_media_format_id").cloned();
    let audio_only = task
        .headers
        .custom
        .get("__velo_media_audio_only")
        .map(|v| v == "1")
        .unwrap_or(task.category == Category::Music);
    let audio_format = task
        .headers
        .custom
        .get("__velo_media_audio_format")
        .cloned()
        .unwrap_or_else(|| "mp3".to_string());
    let subtitles = task
        .headers
        .custom
        .get("__velo_media_subtitles")
        .cloned()
        .unwrap_or_else(|| "none".to_string());

    let target_dir = PathBuf::from(&task.save_dir);
    let stem = Path::new(&task.filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("media")
        .to_string();
    let output_template_str = target_dir
        .join(format!("{}.%(ext)s", stem))
        .to_string_lossy()
        .to_string();

    let task_id = task.id.clone();
    let final_path = PathBuf::from(&task.file_path);
    let filename_for_toast = task.filename.clone();
    let url = task.url.clone();
    let headers = task.headers.clone();

    let _ = mgr
        .db
        .update_download_status(&task_id, DownloadStatus::Downloading, None, None);

    tokio::spawn(async move {
        let mut cmd = Command::new(ytdlp);
        configure_no_window(&mut cmd);
        configure_ytdlp_env(&mut cmd);
        cmd.args([
            "--continue",
            "--newline",
            "--no-playlist",
            "--no-warnings",
            "--encoding",
            "utf-8",
            "--progress-template",
            "download:VELO|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s",
            "-o",
            &output_template_str,
        ]);

        if let Some(ref ff_path) = ffmpeg {
            if let Some(ff_dir) = ff_path.parent() {
                cmd.args(["--ffmpeg-location", &ff_dir.to_string_lossy()]);
            }
        }

        if audio_only {
            cmd.args(["-x", "--audio-format", &audio_format, "--audio-quality", "0"]);
            if let Some(ref fid) = format_id {
                if !fid.is_empty() && fid != "bestaudio" && fid != "audio_mp3" {
                    cmd.args(["-f", fid]);
                }
            }
        } else {
            let fmt_expr = format_expr_from_id(format_id.as_deref());
            cmd.args(["-f", &fmt_expr, "--merge-output-format", "mp4"]);
        }

        if subtitles == "srt" || subtitles == "embed" {
            cmd.args([
                "--write-subs",
                "--write-auto-subs",
                "--sub-langs",
                "tr,en",
                "--convert-subs",
                "srt",
            ]);
            if subtitles == "embed" && !audio_only {
                cmd.arg("--embed-subs");
            }
        }

        let _cookie_guard = apply_ytdlp_options(&mut cmd, &url, Some(&headers), true);
        cmd.arg(&url);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("yt-dlp başlatılamadı: {}", e);
                let _ = mgr
                    .db
                    .update_download_status(&task_id, DownloadStatus::Error, Some(&msg), None);
                let _ = mgr.progress_tx.send(ProgressEvent {
                    download_id: task_id.clone(),
                    status: DownloadStatus::Error,
                    total_bytes: 0,
                    downloaded_bytes: 0,
                    speed_bps: 0,
                    eta_seconds: None,
                    segments: vec![],
                    error_message: Some(msg),
                });
                mgr.unregister_external_handle(&task_id).await;
                return;
            }
        };

        let mut last_downloaded: u64 = task.downloaded_bytes;
        let mut last_total: u64 = task.total_bytes;

        let stderr_handle = child.stderr.take().map(|stderr| {
            tokio::spawn(async move {
                let mut err_lines = Vec::new();
                let mut reader = BufReader::new(stderr);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            let line = String::from_utf8_lossy(&buf).trim().to_string();
                            if !line.is_empty() {
                                err_lines.push(line);
                                if err_lines.len() > 8 {
                                    err_lines.remove(0);
                                }
                            }
                        }
                    }
                }
                err_lines
            })
        });

        let mut was_cancelled = false;

        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let read_res = tokio::select! {
                    _ = cancel_token.cancelled() => {
                        was_cancelled = true;
                        let _ = child.kill().await;
                        break;
                    }
                    r = reader.read_until(b'\n', &mut buf) => r,
                };
                match read_res {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                let line = String::from_utf8_lossy(&buf).trim().to_string();
                if let Some(rest) = line.strip_prefix("VELO|") {
                    let parts: Vec<&str> = rest.split('|').collect();
                    if parts.len() >= 5 {
                        let dl = parts[0].trim().parse::<f64>().unwrap_or(0.0) as u64;
                        let tot = parts[1]
                            .trim()
                            .parse::<f64>()
                            .ok()
                            .or_else(|| parts[2].trim().parse::<f64>().ok())
                            .unwrap_or(0.0) as u64;
                        let spd = parts[3].trim().parse::<f64>().unwrap_or(0.0) as u64;
                        let eta = parts[4].trim().parse::<f64>().ok().map(|v| v as u64);

                        last_downloaded = dl;
                        if tot > 0 {
                            last_total = tot;
                        }
                        let _ = mgr
                            .db
                            .update_download_progress(&task_id, last_downloaded, last_total);
                        let _ = mgr.db.update_segment_progress(
                            &task_id,
                            0,
                            last_downloaded,
                            "active",
                        );

                        let _ = mgr.progress_tx.send(ProgressEvent {
                            download_id: task_id.clone(),
                            status: DownloadStatus::Downloading,
                            total_bytes: last_total,
                            downloaded_bytes: last_downloaded,
                            speed_bps: spd,
                            eta_seconds: eta,
                            segments: vec![SegmentState {
                                id: 0,
                                download_id: task_id.clone(),
                                segment_index: 0,
                                start_byte: 0,
                                end_byte: last_total.saturating_sub(1),
                                downloaded_bytes: last_downloaded,
                                status: "active".to_string(),
                            }],
                            error_message: None,
                        });
                    }
                } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
                    let _ = mgr.db.update_download_status(
                        &task_id,
                        DownloadStatus::Merging,
                        None,
                        None,
                    );
                    let _ = mgr.progress_tx.send(ProgressEvent {
                        download_id: task_id.clone(),
                        status: DownloadStatus::Merging,
                        total_bytes: last_total,
                        downloaded_bytes: last_downloaded,
                        speed_bps: 0,
                        eta_seconds: None,
                        segments: vec![],
                        error_message: None,
                    });
                }
            }
        }

        let status = child.wait().await;
        let stderr_lines = match stderr_handle {
            Some(h) => h.await.unwrap_or_default(),
            None => Vec::new(),
        };

        mgr.unregister_external_handle(&task_id).await;

        if was_cancelled || cancel_token.is_cancelled() {
            let is_paused = pause_flag.load(Ordering::Relaxed);
            if is_paused {
                let _ = mgr
                    .db
                    .update_download_status(&task_id, DownloadStatus::Paused, None, None);
                let _ = mgr
                    .db
                    .update_segment_progress(&task_id, 0, last_downloaded, "paused");
                let _ = mgr.progress_tx.send(ProgressEvent {
                    download_id: task_id,
                    status: DownloadStatus::Paused,
                    total_bytes: last_total,
                    downloaded_bytes: last_downloaded,
                    speed_bps: 0,
                    eta_seconds: None,
                    segments: vec![SegmentState {
                        id: 0,
                        download_id: task.id.clone(),
                        segment_index: 0,
                        start_byte: 0,
                        end_byte: last_total.saturating_sub(1),
                        downloaded_bytes: last_downloaded,
                        status: "paused".to_string(),
                    }],
                    error_message: None,
                });
            } else {
                // Clean up .part / .ytdl files on cancel
                cleanup_media_part_files(&target_dir, &stem);
                let _ = mgr.db.update_download_status(
                    &task_id,
                    DownloadStatus::Cancelled,
                    None,
                    None,
                );
                let _ = mgr.progress_tx.send(ProgressEvent {
                    download_id: task_id,
                    status: DownloadStatus::Cancelled,
                    total_bytes: last_total,
                    downloaded_bytes: last_downloaded,
                    speed_bps: 0,
                    eta_seconds: None,
                    segments: vec![],
                    error_message: None,
                });
            }
            return;
        }

        match status {
            Ok(exit) if exit.success() => {
                let actual_size = Path::new(&final_path)
                    .metadata()
                    .map(|m| m.len())
                    .unwrap_or(last_downloaded.max(last_total));
                let _ = mgr
                    .db
                    .update_download_progress(&task_id, actual_size, actual_size);
                let _ = mgr
                    .db
                    .update_segment_progress(&task_id, 0, actual_size, "completed");
                let _ = mgr.db.update_download_status(
                    &task_id,
                    DownloadStatus::Completed,
                    None,
                    Some(chrono::Utc::now().timestamp()),
                );
                let _ = mgr.progress_tx.send(ProgressEvent {
                    download_id: task_id,
                    status: DownloadStatus::Completed,
                    total_bytes: actual_size,
                    downloaded_bytes: actual_size,
                    speed_bps: 0,
                    eta_seconds: Some(0),
                    segments: vec![SegmentState {
                        id: 0,
                        download_id: task.id.clone(),
                        segment_index: 0,
                        start_byte: 0,
                        end_byte: actual_size.saturating_sub(1),
                        downloaded_bytes: actual_size,
                        status: "completed".to_string(),
                    }],
                    error_message: None,
                });
                crate::notify::show_download_completed_toast(
                    &filename_for_toast,
                    &final_path.to_string_lossy(),
                );
            }
            Ok(exit) => {
                let detail = stderr_lines
                    .iter()
                    .rev()
                    .find(|l| l.contains("ERROR:"))
                    .or_else(|| stderr_lines.last())
                    .cloned()
                    .unwrap_or_else(|| format!("yt-dlp hata koduyla sonlandı: {}", exit));
                crate::append_log(&format!("yt-dlp download failed ({}): {}", exit, detail));
                let _ = mgr.db.update_download_status(
                    &task_id,
                    DownloadStatus::Error,
                    Some(&detail),
                    None,
                );
                let _ = mgr.progress_tx.send(ProgressEvent {
                    download_id: task_id,
                    status: DownloadStatus::Error,
                    total_bytes: last_total,
                    downloaded_bytes: last_downloaded,
                    speed_bps: 0,
                    eta_seconds: None,
                    segments: vec![],
                    error_message: Some(detail),
                });
            }
            Err(e) => {
                let msg = format!("yt-dlp işlem hatası: {}", e);
                let _ = mgr.db.update_download_status(
                    &task_id,
                    DownloadStatus::Error,
                    Some(&msg),
                    None,
                );
            }
        }
    });

    Ok(())
}

fn cleanup_media_part_files(dir: &Path, stem: &str) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(stem) && (name.ends_with(".part") || name.ends_with(".ytdl")) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
