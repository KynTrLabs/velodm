use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Merging,
    Completed,
    Error,
    Cancelled,
}

impl DownloadStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            DownloadStatus::Queued => "queued",
            DownloadStatus::Downloading => "downloading",
            DownloadStatus::Paused => "paused",
            DownloadStatus::Merging => "merging",
            DownloadStatus::Completed => "completed",
            DownloadStatus::Error => "error",
            DownloadStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "queued" => DownloadStatus::Queued,
            "downloading" => DownloadStatus::Downloading,
            "paused" => DownloadStatus::Paused,
            "merging" => DownloadStatus::Merging,
            "completed" => DownloadStatus::Completed,
            "error" => DownloadStatus::Error,
            "cancelled" => DownloadStatus::Cancelled,
            _ => DownloadStatus::Queued,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Downloads,
    Videos,
    Music,
    Archives,
    Programs,
    Documents,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Downloads => "downloads",
            Category::Videos => "videos",
            Category::Music => "music",
            Category::Archives => "archives",
            Category::Programs => "programs",
            Category::Documents => "documents",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "videos" => Category::Videos,
            "music" => Category::Music,
            "archives" => Category::Archives,
            "programs" => Category::Programs,
            "documents" => Category::Documents,
            _ => Category::Downloads,
        }
    }

    pub fn subfolder_name(&self) -> &'static str {
        match self {
            Category::Downloads => "",
            Category::Videos => "Videos",
            Category::Music => "Music",
            Category::Archives => "Archives",
            Category::Programs => "Programs",
            Category::Documents => "Documents",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DownloadHeaders {
    pub cookie: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    #[serde(default)]
    pub custom: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentState {
    pub id: i64,
    pub download_id: String,
    pub segment_index: u32,
    pub start_byte: u64,
    pub end_byte: u64,
    pub downloaded_bytes: u64,
    pub status: String, // "pending" | "active" | "paused" | "completed" | "error"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub save_dir: String,
    pub file_path: String,
    pub category: Category,
    pub status: DownloadStatus,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub segments_count: u32,
    pub accept_ranges: bool,
    pub etag: Option<String>,
    pub mime_type: Option<String>,
    pub headers: DownloadHeaders,
    pub speed_limit_bps: u64, // 0 = unlimited
    pub error_message: Option<String>,
    pub is_media_task: bool,
    pub created_at: i64,
    pub completed_at: Option<i64>,
    pub segments: Vec<SegmentState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub url: String,
    pub final_url: String,
    pub filename: String,
    pub total_bytes: u64,
    pub accept_ranges: bool,
    pub etag: Option<String>,
    pub mime_type: Option<String>,
    pub suggested_category: Category,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddDownloadRequest {
    pub url: String,
    pub filename: Option<String>,
    pub save_dir: Option<String>,
    pub category: Option<Category>,
    pub segments_count: Option<u32>,
    pub speed_limit_bps: Option<u64>,
    pub headers: Option<DownloadHeaders>,
    pub start_immediately: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub download_id: String,
    pub status: DownloadStatus,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub segments: Vec<SegmentState>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostCompletionAction {
    None,
    Shutdown,
    Sleep,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueConfig {
    pub max_concurrent: u32,
    pub schedule_enabled: bool,
    pub start_time: String, // "HH:MM"
    pub stop_time: String,  // "HH:MM"
    pub post_action: PostCompletionAction,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 3,
            schedule_enabled: false,
            start_time: "02:00".to_string(),
            stop_time: "07:00".to_string(),
            post_action: PostCompletionAction::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub default_download_dir: String,
    pub auto_categorize: bool,
    pub default_segments: u32,
    pub global_speed_limit_bps: u64, // 0 = unlimited
    pub clipboard_watcher_enabled: bool,
    pub minimize_to_tray: bool,
    pub bridge_port: u16,
    pub bridge_token: String,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default = "default_media_quality")]
    pub default_media_quality: String, // "best" | "1080p" | "720p" | "audio_mp3"
}

fn default_media_quality() -> String {
    "best".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        let base_dir = dirs::download_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("C:\\Downloads"))
            .join("VeloDM");
        Self {
            default_download_dir: base_dir.to_string_lossy().to_string(),
            auto_categorize: true,
            default_segments: 8,
            global_speed_limit_bps: 0,
            clipboard_watcher_enabled: true,
            minimize_to_tray: true,
            bridge_port: 17842,
            bridge_token: generate_bridge_token(),
            start_with_windows: false,
            default_media_quality: default_media_quality(),
        }
    }
}

pub fn generate_bridge_token() -> String {
    use rand::Rng;
    let bytes: [u8; 24] = rand::thread_rng().gen();
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub fps: Option<f64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub filesize: Option<u64>,
    pub tbr: Option<f64>,
    pub format_note: Option<String>,
    pub is_audio_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub formats: Vec<MediaFormat>,
    #[serde(default)]
    pub is_playlist: bool,
    #[serde(default)]
    pub playlist_entries: Vec<PlaylistEntry>,
}
