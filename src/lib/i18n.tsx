import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";

export type Language = "en" | "tr";

const STORAGE_KEY = "velodm_lang";

const en = {
  // Sidebar
  "sidebar.engine": "Multi-Segment Engine",
  "sidebar.section.downloads": "Downloads",
  "sidebar.section.categories": "Categories",
  "sidebar.section.tools": "Tools",
  "sidebar.all": "All",
  "sidebar.active": "In Progress",
  "sidebar.completed": "Completed",
  "sidebar.cat.videos": "Videos",
  "sidebar.cat.music": "Music",
  "sidebar.cat.archives": "Archives",
  "sidebar.cat.programs": "Programs",
  "sidebar.cat.documents": "Documents",
  "sidebar.cat.other": "Other",
  "sidebar.tool.media": "Media Downloader",
  "sidebar.tool.scheduler": "Queue & Scheduler",
  "sidebar.totalSpeed": "Total Speed",
  "sidebar.activeCount": "{count} active",
  "sidebar.limit": "Limit: {speed}",
  "sidebar.settings": "Settings & Bridge",

  // TopBar
  "topbar.searchPlaceholder": "Search filename or URL...",
  "topbar.speedUnlimited": "Unlimited",
  "topbar.globalSpeedTitle": "Global Speed Limit",
  "topbar.resumeAllTitle": "Resume All",
  "topbar.resume": "Resume",
  "topbar.pauseAllTitle": "Pause All",
  "topbar.pause": "Pause",
  "topbar.newDownload": "New Download",
  "topbar.switchLanguageTitle": "Switch Language (EN / TR)",

  // Status labels
  "status.downloading": "Downloading",
  "status.queued": "Queued",
  "status.paused": "Paused",
  "status.merging": "Merging",
  "status.completed": "Completed",
  "status.error": "Error",
  "status.cancelled": "Cancelled",

  // DownloadList
  "list.emptyTitle": "No downloads yet",
  "list.emptyDescBefore": "Click ",
  "list.emptyDescAction": "New Download",
  "list.emptyDescAfter": " above, copy a file URL, or start a download from the browser extension.",
  "list.unknownSize": "Unknown",
  "list.pause": "Pause",
  "list.retry": "Retry",
  "list.resume": "Resume",
  "list.refreshUrl": "Refresh Download URL",
  "list.play": "Play",
  "list.openFile": "Open File",
  "list.showInFolder": "Show in Folder",
  "list.delete": "Delete",

  // DownloadDetailPanel
  "detail.resumeSupported": "Resume Supported",
  "detail.refreshUrlTitle": "Refresh expired download URL",
  "detail.refreshUrl": "Refresh URL",
  "detail.taskLimit": "Task Limit:",
  "detail.openFolder": "Open Folder",
  "detail.closePanel": "Close Detail Panel",
  "detail.segmentDistribution": "Segment Distribution ({count} Connections)",
  "detail.segmentTooltip": "Segment #{index}: {downloaded} / {total} ({pct}%)",
  "detail.liveSpeedGraph": "Live Speed Graph",
  "detail.peak": "Peak: {speed}",

  // AddDownloadModal
  "add.title": "Start New Download",
  "add.urlLabel": "Download Address (URL)",
  "add.urlPlaceholder": "https://example.com/file.zip",
  "add.urlError": "Please enter a valid download URL.",
  "add.probe": "Probe",
  "add.size": "Size:",
  "add.multiSegmentResume": "Multi-Segment / Resume",
  "add.singleConnection": "Single Connection",
  "add.filenameLabel": "Filename",
  "add.filenamePlaceholder": "Auto-detected...",
  "add.categoryLabel": "Category",
  "add.saveDirLabel": "Save Folder",
  "add.chooseFolder": "Choose Folder",
  "add.segmentsLabel": "Concurrent Segments",
  "add.connections": "{count} Connections",
  "add.browserSession": "Browser session headers (Cookie / Referer / User-Agent) attached automatically.",
  "add.cancel": "Cancel",
  "add.addToQueue": "Add to Queue",
  "add.downloadNow": "Download Now",

  // MediaDownloaderView
  "media.title": "Media & Stream Downloader (yt-dlp + ffmpeg)",
  "media.subtitle": "Download YouTube single videos, playlists, HLS (.m3u8), and DASH (.mpd) streams with subtitle and quality selection.",
  "media.ready": "Ready",
  "media.notFound": "Not Found",
  "media.urlPlaceholder": "Paste a video, YouTube playlist, or .m3u8 / .mpd link...",
  "media.fetchFormats": "Fetch Formats",
  "media.quickDownloadTitle": "One-click download with default profile: {quality}",
  "media.quickDownload": "Quick Download ({quality})",
  "media.quality.best": "Best Quality (MP4)",
  "media.quality.1080p": "1080p MP4",
  "media.quality.720p": "720p MP4",
  "media.quality.audio_mp3": "Audio Only (MP3)",
  "media.quality.bestShort": "Best",
  "media.playlistBadge": "Playlist ({count})",
  "media.duration": "Duration: {duration}",
  "media.modeVideo": "Video + Audio (MP4)",
  "media.modeAudio": "Audio Only",
  "media.subNone": "No Subtitles",
  "media.subSrt": "EN / TR Subtitles (.srt)",
  "media.subEmbed": "EN / TR Embedded Subtitles",
  "media.playlistSelectError": "Please select at least one playlist video.",
  "media.selectedCount": "Selected:",
  "media.videosUnit": "videos",
  "media.selectAll": "Select All",
  "media.clear": "Clear",
  "media.bestAudio": "Best Audio Quality",
  "media.bestVideoAudio": "Best Video + Audio (Auto)",
  "media.autoMerge": "Automatic merge with ffmpeg",
  "media.saveLocation": "Save To:",
  "media.defaultFolderPlaceholder": "Default VeloDM folder",
  "media.choose": "Browse",
  "media.downloadSelected": "Download Selected ({count})",
  "media.downloadAndMerge": "Download & Merge",

  // QueueSchedulerView
  "scheduler.title": "Queue & Scheduler",
  "scheduler.subtitle": "Limit concurrent downloads, auto-start and pause on a schedule, and trigger a system action when all downloads finish.",
  "scheduler.maxConcurrent": "Max Concurrent Downloads",
  "scheduler.maxConcurrentDesc": "Maximum number of active tasks at once; extra tasks wait in the queue.",
  "scheduler.timeWindow": "Time Window Scheduler",
  "scheduler.timeWindowDesc": "Automatically start queued downloads during the scheduled window and pause when it ends.",
  "scheduler.startTime": "Start Time",
  "scheduler.stopTime": "Stop Time",
  "scheduler.postAction": "When All Downloads Finish",
  "scheduler.actionNone": "Do Nothing",
  "scheduler.actionSleep": "Sleep PC",
  "scheduler.actionShutdown": "Shut Down PC",
  "scheduler.saved": "Saved",
  "scheduler.save": "Save Scheduler",

  // SettingsModal
  "settings.title": "VeloDM Settings & Browser Bridge",
  "settings.languageLabel": "Interface Language",
  "settings.defaultDirLabel": "Default Download Folder",
  "settings.defaultSegmentsLabel": "Default Segment Count (1–16)",
  "settings.segmentsCount": "{count} Segments",
  "settings.defaultMediaQualityLabel": "Default Media / Video Quality (Quick Download Profile)",
  "settings.qualityBest": "Best Quality (4K / 1080p MP4)",
  "settings.startWithWindowsTitle": "Start Silently with Windows in System Tray",
  "settings.startWithWindowsDesc": "Automatically launch VeloDM in the background (--minimized) at Windows startup.",
  "settings.autoCategorizeTitle": "Automatic Category Subfolders",
  "settings.autoCategorizeDesc": "Sort files by extension into Videos, Music, Archives, and other subfolders.",
  "settings.clipboardTitle": "Clipboard URL Watcher",
  "settings.clipboardDesc": "Detect copied file and video URLs automatically and open the download dialog.",
  "settings.minimizeToTrayTitle": "Minimize to System Tray on Close",
  "settings.minimizeToTrayDesc": "Keep downloads running in the background when the window is closed.",
  "settings.bridgeTitle": "Browser Extension Local Bridge (127.0.0.1:{port})",
  "settings.bridgeDesc": "Native Messaging Host uses this token automatically. For the HTTP fallback bridge, paste it into the extension popup:",
  "settings.copied": "Copied",
  "settings.copy": "Copy",
  "settings.cancel": "Cancel",
  "settings.save": "Save",

  // RefreshUrlModal
  "refresh.title": "Refresh Download URL",
  "refresh.descBefore": "Replace the expired link for ",
  "refresh.descAfter": " with a fresh URL. After verifying the file size, downloading will resume from the exact byte it stopped at.",
  "refresh.newUrlLabel": "New Download Address (URL)",
  "refresh.urlError": "Please enter a valid HTTP/HTTPS download URL.",
  "refresh.optionalHeaders": "Optional: Updated Referer / Cookie",
  "refresh.refererPlaceholder": "Referer (optional)",
  "refresh.cookiePlaceholder": "Cookie (optional)",
  "refresh.cancel": "Cancel",
  "refresh.submit": "Verify & Resume",

  // DeleteConfirmModal
  "delete.title": "Delete Download",
  "delete.desc": "Would you like to remove this task only from the VeloDM list, or permanently delete the downloaded file from disk as well?",
  "delete.cancel": "Cancel",
  "delete.listOnly": "Remove from List Only",
  "delete.fromDisk": "Also Delete from Disk",
} as const;

export type TranslationKey = keyof typeof en;

const tr: Record<TranslationKey, string> = {
  // Sidebar
  "sidebar.engine": "Çok Parçalı İndirme Motoru",
  "sidebar.section.downloads": "İndirmeler",
  "sidebar.section.categories": "Kategoriler",
  "sidebar.section.tools": "Araçlar",
  "sidebar.all": "Tümü",
  "sidebar.active": "Devam Edenler",
  "sidebar.completed": "Tamamlananlar",
  "sidebar.cat.videos": "Videolar",
  "sidebar.cat.music": "Müzik",
  "sidebar.cat.archives": "Arşivler",
  "sidebar.cat.programs": "Programlar",
  "sidebar.cat.documents": "Belgeler",
  "sidebar.cat.other": "Diğer",
  "sidebar.tool.media": "Medya İndirici",
  "sidebar.tool.scheduler": "Kuyruk & Zamanlayıcı",
  "sidebar.totalSpeed": "Toplam Hız",
  "sidebar.activeCount": "{count} aktif",
  "sidebar.limit": "Limit: {speed}",
  "sidebar.settings": "Ayarlar & Köprü",

  // TopBar
  "topbar.searchPlaceholder": "Dosya adı veya URL ara...",
  "topbar.speedUnlimited": "Sınırsız",
  "topbar.globalSpeedTitle": "Global Hız Sınırı",
  "topbar.resumeAllTitle": "Tümünü Devam Et",
  "topbar.resume": "Devam Et",
  "topbar.pauseAllTitle": "Tümünü Duraklat",
  "topbar.pause": "Duraklat",
  "topbar.newDownload": "Yeni İndirme",
  "topbar.switchLanguageTitle": "Dili Değiştir (EN / TR)",

  // Status labels
  "status.downloading": "İndiriliyor",
  "status.queued": "Kuyrukta",
  "status.paused": "Duraklatıldı",
  "status.merging": "Birleştiriliyor",
  "status.completed": "Tamamlandı",
  "status.error": "Hata",
  "status.cancelled": "İptal",

  // DownloadList
  "list.emptyTitle": "Henüz indirme yok",
  "list.emptyDescBefore": "Sağ üstteki ",
  "list.emptyDescAction": "Yeni İndirme",
  "list.emptyDescAfter": " butonunu kullanın, bir dosya linki kopyalayın veya tarayıcı eklentisinden indirme başlatın.",
  "list.unknownSize": "Bilinmiyor",
  "list.pause": "Duraklat",
  "list.retry": "Yeniden Dene",
  "list.resume": "Devam Et",
  "list.refreshUrl": "İndirme Adresini Yenile",
  "list.play": "Oynat",
  "list.openFile": "Dosyayı Aç",
  "list.showInFolder": "Klasörde Göster",
  "list.delete": "Sil",

  // DownloadDetailPanel
  "detail.resumeSupported": "Resume Destekli",
  "detail.refreshUrlTitle": "Süresi dolan indirme adresini yenile",
  "detail.refreshUrl": "Adresi Yenile",
  "detail.taskLimit": "Görev Limiti:",
  "detail.openFolder": "Klasörü Aç",
  "detail.closePanel": "Detay Panelini Kapat",
  "detail.segmentDistribution": "Parça Dağılımı ({count} Bağlantı)",
  "detail.segmentTooltip": "Parça #{index}: {downloaded} / {total} ({pct}%)",
  "detail.liveSpeedGraph": "Anlık Hız Grafiği",
  "detail.peak": "Tepe: {speed}",

  // AddDownloadModal
  "add.title": "Yeni İndirme Başlat",
  "add.urlLabel": "İndirme Adresi (URL)",
  "add.urlPlaceholder": "https://example.com/dosya.zip",
  "add.urlError": "Lütfen geçerli bir indirme URL'si girin.",
  "add.probe": "Analiz",
  "add.size": "Boyut:",
  "add.multiSegmentResume": "Çok Parçalı / Resume",
  "add.singleConnection": "Tek Bağlantı",
  "add.filenameLabel": "Dosya Adı",
  "add.filenamePlaceholder": "Otomatik algılanır...",
  "add.categoryLabel": "Kategori",
  "add.saveDirLabel": "Hedef Klasör",
  "add.chooseFolder": "Klasör Seç",
  "add.segmentsLabel": "Eşzamanlı Parça Sayısı",
  "add.connections": "{count} Bağlantı",
  "add.browserSession": "Tarayıcı oturumu (Cookie / Referer / User-Agent) otomatik olarak eklendi.",
  "add.cancel": "İptal",
  "add.addToQueue": "Kuyruğa Ekle",
  "add.downloadNow": "Şimdi İndir",

  // MediaDownloaderView
  "media.title": "Medya & Akış İndirici (yt-dlp + ffmpeg)",
  "media.subtitle": "YouTube tek video, oynatma listesi (playlist), HLS (.m3u8) ve DASH (.mpd) akışlarını altyazı ve kalite seçerek indirin.",
  "media.ready": "Hazır",
  "media.notFound": "Bulunamadı",
  "media.urlPlaceholder": "Video, YouTube oynatma listesi veya .m3u8 / .mpd linkini yapıştırın...",
  "media.fetchFormats": "Formatları Getir",
  "media.quickDownloadTitle": "Varsayılan profille tek tıkla indir: {quality}",
  "media.quickDownload": "Hızlı İndir ({quality})",
  "media.quality.best": "En İyi Kalite (MP4)",
  "media.quality.1080p": "1080p MP4",
  "media.quality.720p": "720p MP4",
  "media.quality.audio_mp3": "Sadece Ses (MP3)",
  "media.quality.bestShort": "En İyi",
  "media.playlistBadge": "Oynatma Listesi ({count})",
  "media.duration": "Süre: {duration}",
  "media.modeVideo": "Video + Ses (MP4)",
  "media.modeAudio": "Sadece Ses",
  "media.subNone": "Altyazı Yok",
  "media.subSrt": "TR / EN Altyazı (.srt)",
  "media.subEmbed": "TR / EN Gömülü Altyazı",
  "media.playlistSelectError": "Lütfen en az bir oynatma listesi videosu seçin.",
  "media.selectedCount": "Seçili:",
  "media.videosUnit": "video",
  "media.selectAll": "Tümünü Seç",
  "media.clear": "Temizle",
  "media.bestAudio": "En İyi Ses Kalitesi",
  "media.bestVideoAudio": "En İyi Video + Ses (Otomatik)",
  "media.autoMerge": "ffmpeg ile otomatik birleştirme",
  "media.saveLocation": "Kayıt Yeri:",
  "media.defaultFolderPlaceholder": "Varsayılan VeloDM klasörü",
  "media.choose": "Seç",
  "media.downloadSelected": "Seçilenleri İndir ({count})",
  "media.downloadAndMerge": "İndir ve Birleştir",

  // QueueSchedulerView
  "scheduler.title": "Kuyruk & Zamanlayıcı",
  "scheduler.subtitle": "Eşzamanlı indirme sayısını sınırlayın, belirli saatlerde otomatik başlatıp durdurun ve tüm indirmeler bitince sistem aksiyonu tanımlayın.",
  "scheduler.maxConcurrent": "Eşzamanlı Maksimum İndirme",
  "scheduler.maxConcurrentDesc": "Aynı anda aktif olacak maksimum görev sayısı; fazlası kuyrukta bekler.",
  "scheduler.timeWindow": "Saat Zamanlayıcısı",
  "scheduler.timeWindowDesc": "Belirtilen saat aralığında kuyruktaki indirmeleri otomatik başlat, bitişte duraklat.",
  "scheduler.startTime": "Başlangıç Saati",
  "scheduler.stopTime": "Durdurma Saati",
  "scheduler.postAction": "Tüm İndirmeler Bitince",
  "scheduler.actionNone": "Hiçbir Şey Yapma",
  "scheduler.actionSleep": "Uyku Moduna Al",
  "scheduler.actionShutdown": "PC'yi Kapat",
  "scheduler.saved": "Kaydedildi",
  "scheduler.save": "Zamanlayıcıyı Kaydet",

  // SettingsModal
  "settings.title": "VeloDM Ayarları & Tarayıcı Köprüsü",
  "settings.languageLabel": "Arayüz Dili",
  "settings.defaultDirLabel": "Varsayılan İndirme Klasörü",
  "settings.defaultSegmentsLabel": "Varsayılan Parça Sayısı (1–16)",
  "settings.segmentsCount": "{count} Parça",
  "settings.defaultMediaQualityLabel": "Varsayılan Medya / Video Kalitesi (Hızlı İndirme Profili)",
  "settings.qualityBest": "En İyi Kalite (4K / 1080p MP4)",
  "settings.startWithWindowsTitle": "Windows ile Sistem Tepsisinde Sessiz Başlat",
  "settings.startWithWindowsDesc": "Bilgisayar açıldığında VeloDM'i arka planda (--minimized) otomatik başlat.",
  "settings.autoCategorizeTitle": "Otomatik Kategori Klasörleme",
  "settings.autoCategorizeDesc": "Dosyaları uzantısına göre Videos, Music, Archives vb. alt klasörlere ayır.",
  "settings.clipboardTitle": "Pano (Clipboard) Link İzleyici",
  "settings.clipboardDesc": "Kopyalanan dosya ve video linklerini otomatik algılayıp onay penceresi aç.",
  "settings.minimizeToTrayTitle": "Kapatınca Sistem Tepsisine Küçült",
  "settings.minimizeToTrayDesc": "Pencere kapatıldığında arka planda indirmelere devam et.",
  "settings.bridgeTitle": "Tarayıcı Eklentisi Yerel Köprü (127.0.0.1:{port})",
  "settings.bridgeDesc": "Native Messaging Host otomatik olarak bu token'ı kullanır. HTTP yedek köprüsü için eklenti popup'ına yapıştırabilirsiniz:",
  "settings.copied": "Kopyalandı",
  "settings.copy": "Kopyala",
  "settings.cancel": "Vazgeç",
  "settings.save": "Kaydet",

  // RefreshUrlModal
  "refresh.title": "İndirme Adresini Yenile",
  "refresh.descBefore": "",
  "refresh.descAfter": " için süresi dolan bağlantıyı yeni linkle değiştirin. Boyut doğrulandıktan sonra kaldığı byte'tan devam edecektir.",
  "refresh.newUrlLabel": "Yeni İndirme Adresi (URL)",
  "refresh.urlError": "Lütfen geçerli bir HTTP/HTTPS indirme adresi girin.",
  "refresh.optionalHeaders": "İsteğe Bağlı: Güncel Referer / Cookie",
  "refresh.refererPlaceholder": "Referer (isteğe bağlı)",
  "refresh.cookiePlaceholder": "Cookie (isteğe bağlı)",
  "refresh.cancel": "Vazgeç",
  "refresh.submit": "Doğrula ve Devam Et",

  // DeleteConfirmModal
  "delete.title": "İndirmeyi Sil",
  "delete.desc": "Bu görevi yalnızca VeloDM listesinden mi kaldırmak istersiniz, yoksa inen dosyayı diskten de kalıcı olarak silmek mi istersiniz?",
  "delete.cancel": "İptal",
  "delete.listOnly": "Sadece Listeden Kaldır",
  "delete.fromDisk": "Diskten de Sil",
};

const DICTIONARIES: Record<Language, Record<TranslationKey, string>> = {
  en,
  tr,
};

function detectInitialLanguage(): Language {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "en" || saved === "tr") {
      return saved;
    }
  } catch {
    // ignore storage errors
  }
  if (typeof navigator !== "undefined" && navigator.language.toLowerCase().startsWith("tr")) {
    return "tr";
  }
  return "en";
}

interface I18nContextValue {
  lang: Language;
  setLang: (lang: Language) => void;
  toggleLang: () => void;
  t: (key: TranslationKey, params?: Record<string, string | number>) => string;
}

const I18nContext = createContext<I18nContextValue | null>(null);

export const LanguageProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<Language>(detectInitialLanguage);

  const setLang = useCallback((next: Language) => {
    setLangState(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
  }, []);

  const toggleLang = useCallback(() => {
    setLangState((prev) => {
      const next: Language = prev === "en" ? "tr" : "en";
      try {
        localStorage.setItem(STORAGE_KEY, next);
      } catch {
        // ignore storage errors
      }
      return next;
    });
  }, []);

  useEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.lang = lang;
    }
  }, [lang]);

  const t = useCallback(
    (key: TranslationKey, params?: Record<string, string | number>): string => {
      let template = DICTIONARIES[lang][key] ?? en[key] ?? key;
      if (params) {
        for (const [k, v] of Object.entries(params)) {
          template = template.replace(new RegExp(`\\{${k}\\}`, "g"), String(v));
        }
      }
      return template;
    },
    [lang]
  );

  const value = useMemo(
    () => ({ lang, setLang, toggleLang, t }),
    [lang, setLang, toggleLang, t]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error("useI18n must be used within a LanguageProvider");
  }
  return ctx;
}
