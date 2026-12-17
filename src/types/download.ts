export type DownloadStatus =
  | "queued"
  | "downloading"
  | "paused"
  | "merging"
  | "completed"
  | "error"
  | "cancelled";

export type Category =
  | "downloads"
  | "videos"
  | "music"
  | "archives"
  | "programs"
  | "documents";

export type SidebarFilter =
  | "all"
  | "active"
  | "completed"
  | Category
  | "media"
  | "scheduler";

export interface DownloadHeaders {
  cookie?: string | null;
  referer?: string | null;
  user_agent?: string | null;
  custom?: Record<string, string>;
}

export interface SegmentState {
  id: number;
  download_id: string;
  segment_index: number;
  start_byte: number;
  end_byte: number;
  downloaded_bytes: number;
  status: string; // "pending" | "active" | "paused" | "completed" | "error" | "cancelled"
}

export interface DownloadTask {
  id: string;
  url: string;
  filename: string;
  save_dir: string;
  file_path: string;
  category: Category;
  status: DownloadStatus;
  total_bytes: number;
  downloaded_bytes: number;
  speed_bps: number;
  eta_seconds: number | null;
  segments_count: number;
  accept_ranges: boolean;
  etag: string | null;
  mime_type: string | null;
  headers: DownloadHeaders;
  speed_limit_bps: number;
  error_message: string | null;
  is_media_task: boolean;
  created_at: number;
  completed_at: number | null;
  segments: SegmentState[];
}

export interface ProbeResult {
  url: string;
  final_url: string;
  filename: string;
  total_bytes: number;
  accept_ranges: boolean;
  etag: string | null;
  mime_type: string | null;
  suggested_category: Category;
}

export interface AddDownloadRequest {
  url: string;
  filename?: string | null;
  save_dir?: string | null;
  category?: Category | null;
  segments_count?: number | null;
  speed_limit_bps?: number | null;
  headers?: DownloadHeaders | null;
  start_immediately: boolean;
}

export interface ProgressEvent {
  download_id: string;
  status: DownloadStatus;
  total_bytes: number;
  downloaded_bytes: number;
  speed_bps: number;
  eta_seconds: number | null;
  segments: SegmentState[];
  error_message: string | null;
}

export type PostCompletionAction = "none" | "shutdown" | "sleep";

export interface QueueConfig {
  max_concurrent: number;
  schedule_enabled: boolean;
  start_time: string;
  stop_time: string;
  post_action: PostCompletionAction;
}

export interface AppSettings {
  default_download_dir: string;
  auto_categorize: boolean;
  default_segments: number;
  global_speed_limit_bps: number;
  clipboard_watcher_enabled: boolean;
  minimize_to_tray: boolean;
  bridge_port: number;
  bridge_token: string;
  start_with_windows: boolean;
  default_media_quality: string; // "best" | "1080p" | "720p" | "audio_mp3"
}

export interface SidecarStatus {
  yt_dlp_found: boolean;
  yt_dlp_path: string | null;
  ffmpeg_found: boolean;
  ffmpeg_path: string | null;
}

export interface MediaFormat {
  format_id: string;
  ext: string;
  resolution: string;
  fps: number | null;
  vcodec: string | null;
  acodec: string | null;
  filesize: number | null;
  tbr: number | null;
  format_note: string | null;
  is_audio_only: boolean;
}

export interface PlaylistEntry {
  id: string;
  url: string;
  title: string;
  duration: number | null;
}

export interface MediaInfo {
  url: string;
  title: string;
  uploader: string | null;
  duration: number | null;
  thumbnail: string | null;
  formats: MediaFormat[];
  is_playlist: boolean;
  playlist_entries: PlaylistEntry[];
}

export interface DownloadMediaRequest {
  url: string;
  format_id?: string | null;
  audio_only: boolean;
  audio_format?: string | null;
  title?: string | null;
  save_dir?: string | null;
  headers?: DownloadHeaders | null;
  subtitles?: string | null; // "none" | "srt" | "embed"
}

export interface IncomingBrowserDownload {
  url: string;
  filename?: string | null;
  referer?: string | null;
  cookie?: string | null;
  user_agent?: string | null;
  custom_headers?: Record<string, string>;
  auto_start?: boolean;
}

export interface IncomingBrowserMedia {
  url: string;
  title?: string | null;
  referer?: string | null;
  cookie?: string | null;
  user_agent?: string | null;
  custom_headers?: Record<string, string>;
}
