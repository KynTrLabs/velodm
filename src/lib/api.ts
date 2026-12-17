import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AddDownloadRequest,
  AppSettings,
  DownloadHeaders,
  DownloadMediaRequest,
  DownloadTask,
  IncomingBrowserDownload,
  IncomingBrowserMedia,
  MediaInfo,
  ProbeResult,
  ProgressEvent,
  QueueConfig,
  SidecarStatus,
} from "../types/download";

export const api = {
  frontendReady: () =>
    invoke<{
      downloads: IncomingBrowserDownload[];
      media: IncomingBrowserMedia[];
    }>("frontend_ready"),
  listDownloads: () => invoke<DownloadTask[]>("list_downloads"),
  probeUrl: (url: string, headers?: DownloadHeaders | null) =>
    invoke<ProbeResult>("probe_download_url", { url, headers: headers ?? null }),
  addDownload: (req: AddDownloadRequest) => invoke<DownloadTask>("add_download", { req }),
  pauseDownload: (id: string) => invoke<void>("pause_download", { id }),
  resumeDownload: (id: string) => invoke<void>("resume_download", { id }),
  pauseAll: () => invoke<void>("pause_all_downloads"),
  resumeAll: () => invoke<void>("resume_all_downloads"),
  cancelDownload: (id: string) => invoke<void>("cancel_download", { id }),
  deleteDownload: (id: string, deleteFile: boolean) =>
    invoke<void>("delete_download", { id, deleteFile }),
  setTaskSpeedLimit: (id: string, bps: number) =>
    invoke<void>("set_task_speed_limit", { id, bps }),
  refreshDownloadUrl: (
    id: string,
    newUrl: string,
    headers?: DownloadHeaders | null,
    resumeAfter = true
  ) =>
    invoke<DownloadTask>("refresh_download_url", {
      id,
      newUrl,
      headers: headers ?? null,
      resumeAfter,
    }),

  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),

  getQueueConfig: () => invoke<QueueConfig>("get_queue_config"),
  updateQueueConfig: (config: QueueConfig) =>
    invoke<QueueConfig>("update_queue_config", { config }),

  checkMediaSidecars: () => invoke<SidecarStatus>("check_media_sidecars"),
  probeMediaUrl: (url: string, headers?: DownloadHeaders | null) =>
    invoke<MediaInfo>("probe_media_url", { url, headers: headers ?? null }),
  downloadMedia: (req: DownloadMediaRequest) =>
    invoke<DownloadTask>("download_media", { req }),

  openFile: (path: string) => invoke<void>("open_downloaded_file", { path }),
  openInFolder: (path: string) => invoke<void>("open_in_folder", { path }),

  pickFolder: async (defaultPath?: string, title?: string): Promise<string | null> => {
    const isTr = typeof document !== "undefined" && document.documentElement.lang === "tr";
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath,
      title: title ?? (isTr ? "İndirme Klasörünü Seç" : "Select Download Folder"),
    });
    return typeof selected === "string" ? selected : null;
  },

  onProgress: (cb: (evt: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("download-progress", (e) => cb(e.payload)),
  onDownloadAdded: (cb: (task: DownloadTask) => void): Promise<UnlistenFn> =>
    listen<DownloadTask>("download-added", (e) => cb(e.payload)),
  onClipboardUrl: (cb: (url: string) => void): Promise<UnlistenFn> =>
    listen<string>("clipboard-url", (e) => cb(e.payload)),
  onIncomingDownload: (cb: (req: IncomingBrowserDownload) => void): Promise<UnlistenFn> =>
    listen<IncomingBrowserDownload>("incoming-download", (e) => cb(e.payload)),
  onIncomingMedia: (cb: (req: IncomingBrowserMedia) => void): Promise<UnlistenFn> =>
    listen<IncomingBrowserMedia>("incoming-media", (e) => cb(e.payload)),
  onSettingsUpdated: (cb: (s: AppSettings) => void): Promise<UnlistenFn> =>
    listen<AppSettings>("settings-updated", (e) => cb(e.payload)),
};
