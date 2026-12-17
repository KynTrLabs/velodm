import type { Category, DownloadStatus } from "../types/download";
import type { Language } from "./i18n";

export function formatBytes(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let val = bytes;
  while (val >= 1024 && i < units.length - 1) {
    val /= 1024;
    i++;
  }
  const decimals = i === 0 ? 0 : i >= 2 ? 2 : 1;
  return `${val.toFixed(decimals)} ${units[i]}`;
}

export function formatSpeed(bps: number | null | undefined): string {
  if (!bps || bps <= 0) return "0.00 MB/s";
  if (bps < 1024) return `${bps.toFixed(0)} B/s`;
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(1)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(2)} MB/s`;
}

export function formatEta(
  seconds: number | null | undefined,
  lang: Language = "en"
): string {
  if (seconds === null || seconds === undefined || seconds < 0) return "--:--";
  if (seconds === 0) return lang === "tr" ? "0sn" : "0s";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  if (lang === "tr") {
    if (h > 0) return `${h}sa ${m.toString().padStart(2, "0")}dk`;
    if (m > 0) return `${m}dk ${s.toString().padStart(2, "0")}sn`;
    return `${s}sn`;
  }
  if (h > 0) return `${h}h ${m.toString().padStart(2, "0")}m`;
  if (m > 0) return `${m}m ${s.toString().padStart(2, "0")}s`;
  return `${s}s`;
}

export function formatDuration(seconds: number | null | undefined): string {
  if (!seconds || seconds <= 0) return "--:--";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  if (h > 0) {
    return `${h}:${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}`;
  }
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function calcPercent(downloaded: number, total: number): number {
  if (!total || total <= 0) return 0;
  return Math.min(100, Math.max(0, (downloaded / total) * 100));
}

export function statusLabel(status: DownloadStatus, lang: Language = "en"): string {
  if (lang === "tr") {
    switch (status) {
      case "downloading":
        return "İndiriliyor";
      case "queued":
        return "Kuyrukta";
      case "paused":
        return "Duraklatıldı";
      case "merging":
        return "Birleştiriliyor";
      case "completed":
        return "Tamamlandı";
      case "error":
        return "Hata";
      case "cancelled":
        return "İptal";
    }
  }
  switch (status) {
    case "downloading":
      return "Downloading";
    case "queued":
      return "Queued";
    case "paused":
      return "Paused";
    case "merging":
      return "Merging";
    case "completed":
      return "Completed";
    case "error":
      return "Error";
    case "cancelled":
      return "Cancelled";
  }
}

export function categoryLabel(cat: Category, lang: Language = "en"): string {
  if (lang === "tr") {
    switch (cat) {
      case "downloads":
        return "Diğer";
      case "videos":
        return "Videolar";
      case "music":
        return "Müzik";
      case "archives":
        return "Arşivler";
      case "programs":
        return "Programlar";
      case "documents":
        return "Belgeler";
    }
  }
  switch (cat) {
    case "downloads":
      return "Other";
    case "videos":
      return "Videos";
    case "music":
      return "Music";
    case "archives":
      return "Archives";
    case "programs":
      return "Programs";
    case "documents":
      return "Documents";
  }
}
