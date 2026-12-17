import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Film,
  FolderOpen,
  ListVideo,
  Loader2,
  Music,
  Search,
  Sparkles,
  Subtitles,
  Zap,
} from "lucide-react";
import { api } from "../lib/api";
import { formatBytes, formatDuration } from "../lib/format";
import { useI18n } from "../lib/i18n";
import type {
  DownloadHeaders,
  MediaInfo,
  SidecarStatus,
} from "../types/download";

interface MediaDownloaderViewProps {
  initialUrl?: string;
  initialHeaders?: DownloadHeaders | null;
  defaultDownloadDir?: string;
  defaultMediaQuality?: string;
  onStarted: (taskId: string) => void;
}

export const MediaDownloaderView: React.FC<MediaDownloaderViewProps> = ({
  initialUrl = "",
  initialHeaders,
  defaultDownloadDir = "",
  defaultMediaQuality = "best",
  onStarted,
}) => {
  const { t } = useI18n();
  const qualityLabels: Record<string, string> = {
    best: t("media.quality.best"),
    "1080p": t("media.quality.1080p"),
    "720p": t("media.quality.720p"),
    audio_mp3: t("media.quality.audio_mp3"),
  };
  const [url, setUrl] = useState(initialUrl);
  const [saveDir, setSaveDir] = useState(defaultDownloadDir);
  const [sidecars, setSidecars] = useState<SidecarStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [mediaInfo, setMediaInfo] = useState<MediaInfo | null>(null);
  const [selectedFormatId, setSelectedFormatId] = useState<string>("best");
  const [mode, setMode] = useState<"video" | "audio">(
    defaultMediaQuality === "audio_mp3" ? "audio" : "video"
  );
  const [audioFormat, setAudioFormat] = useState<"mp3" | "m4a">("mp3");
  const [subtitles, setSubtitles] = useState<"none" | "srt" | "embed">("none");
  const [selectedPlaylistIds, setSelectedPlaylistIds] = useState<Set<string>>(
    new Set()
  );
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.checkMediaSidecars().then(setSidecars).catch(() => {});
  }, []);

  useEffect(() => {
    if (defaultDownloadDir && !saveDir) {
      setSaveDir(defaultDownloadDir);
    }
  }, [defaultDownloadDir, saveDir]);

  useEffect(() => {
    if (initialUrl) {
      setUrl(initialUrl);
      handleProbe(initialUrl);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialUrl]);

  const handleBrowse = async () => {
    const picked = await api.pickFolder(saveDir || defaultDownloadDir || undefined);
    if (picked) setSaveDir(picked);
  };

  const handleProbe = async (target?: string) => {
    const u = (target ?? url).trim();
    if (!u) return;
    setLoading(true);
    setError(null);
    setMediaInfo(null);
    try {
      const info = await api.probeMediaUrl(u, initialHeaders);
      setMediaInfo(info);
      if (info.is_playlist) {
        setSelectedPlaylistIds(new Set(info.playlist_entries.map((e) => e.id)));
      } else {
        setSelectedFormatId(
          defaultMediaQuality === "audio_mp3" ? "bestaudio" : defaultMediaQuality
        );
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleQuickDownload = async () => {
    const u = url.trim();
    if (!u) return;
    setDownloading(true);
    setError(null);
    try {
      const isAudio = defaultMediaQuality === "audio_mp3";
      const task = await api.downloadMedia({
        url: u,
        format_id: isAudio ? "bestaudio" : defaultMediaQuality,
        audio_only: isAudio,
        audio_format: isAudio ? "mp3" : null,
        title: mediaInfo?.title ?? null,
        save_dir: saveDir.trim() || null,
        headers: initialHeaders ?? null,
        subtitles,
      });
      onStarted(task.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setDownloading(false);
    }
  };

  const handleDownload = async () => {
    if (!url.trim()) return;
    setDownloading(true);
    setError(null);
    try {
      if (mediaInfo?.is_playlist) {
        const chosen = mediaInfo.playlist_entries.filter((e) =>
          selectedPlaylistIds.has(e.id)
        );
        if (chosen.length === 0) {
          setError(t("media.playlistSelectError"));
          setDownloading(false);
          return;
        }
        let firstId = "";
        for (const entry of chosen) {
          const t = await api.downloadMedia({
            url: entry.url,
            format_id:
              mode === "audio"
                ? "bestaudio"
                : defaultMediaQuality === "audio_mp3"
                  ? "best"
                  : defaultMediaQuality,
            audio_only: mode === "audio",
            audio_format: mode === "audio" ? audioFormat : null,
            title: entry.title,
            save_dir: saveDir.trim() || null,
            headers: initialHeaders ?? null,
            subtitles,
          });
          if (!firstId) firstId = t.id;
        }
        if (firstId) onStarted(firstId);
      } else {
        const task = await api.downloadMedia({
          url: url.trim(),
          format_id: selectedFormatId,
          audio_only: mode === "audio",
          audio_format: mode === "audio" ? audioFormat : null,
          title: mediaInfo?.title ?? null,
          save_dir: saveDir.trim() || null,
          headers: initialHeaders ?? null,
          subtitles,
        });
        onStarted(task.id);
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setDownloading(false);
    }
  };

  const togglePlaylistItem = (id: string) => {
    setSelectedPlaylistIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const filteredFormats =
    mediaInfo?.formats.filter((f) =>
      mode === "audio" ? f.is_audio_only : !f.is_audio_only
    ) ?? [];

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-5">
      <div>
        <h1 className="text-[18px] font-semibold text-[#F3F4F6] flex items-center gap-2">
          <Sparkles className="w-5 h-5 text-[#06B6D4]" />
          {t("media.title")}
        </h1>
        <p className="text-[13px] text-[#9CA3AF] mt-1">
          {t("media.subtitle")}
        </p>
      </div>

      {/* Sidecar Status Bar */}
      {sidecars && (
        <div className="flex flex-wrap items-center gap-3 text-[12px]">
          <span
            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border ${
              sidecars.yt_dlp_found
                ? "bg-[#10B981]/10 border-[#10B981]/30 text-[#10B981]"
                : "bg-[#F59E0B]/10 border-[#F59E0B]/30 text-[#F59E0B]"
            }`}
          >
            {sidecars.yt_dlp_found ? (
              <CheckCircle2 className="w-3.5 h-3.5" />
            ) : (
              <AlertTriangle className="w-3.5 h-3.5" />
            )}
            yt-dlp: {sidecars.yt_dlp_found ? t("media.ready") : t("media.notFound")}
          </span>
          <span
            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border ${
              sidecars.ffmpeg_found
                ? "bg-[#10B981]/10 border-[#10B981]/30 text-[#10B981]"
                : "bg-[#F59E0B]/10 border-[#F59E0B]/30 text-[#F59E0B]"
            }`}
          >
            {sidecars.ffmpeg_found ? (
              <CheckCircle2 className="w-3.5 h-3.5" />
            ) : (
              <AlertTriangle className="w-3.5 h-3.5" />
            )}
            ffmpeg: {sidecars.ffmpeg_found ? t("media.ready") : t("media.notFound")}
          </span>
        </div>
      )}

      {/* URL Input Card */}
      <div className="rounded-2xl bg-[#161B26] border border-[#232B3B] p-4 space-y-3">
        <div className="flex flex-wrap gap-2.5">
          <input
            type="url"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleProbe()}
            placeholder={t("media.urlPlaceholder")}
            className="flex-1 min-w-[260px] px-3.5 py-2.5 text-[13.5px] rounded-xl bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6] placeholder:text-[#6B7280]"
          />
          <button
            onClick={() => handleProbe()}
            disabled={loading || !url.trim()}
            className="px-4 py-2.5 rounded-xl bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[#F3F4F6] text-[13px] font-medium flex items-center gap-2 disabled:opacity-50 cursor-pointer"
          >
            {loading ? (
              <Loader2 className="w-4 h-4 animate-spin text-[#06B6D4]" />
            ) : (
              <Search className="w-4 h-4 text-[#06B6D4]" />
            )}
            {t("media.fetchFormats")}
          </button>
          <button
            onClick={handleQuickDownload}
            disabled={downloading || !url.trim()}
            title={t("media.quickDownloadTitle", {
              quality: qualityLabels[defaultMediaQuality] ?? defaultMediaQuality,
            })}
            className="px-4 py-2.5 rounded-xl accent-gradient accent-gradient-hover text-white text-[13px] font-medium flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
          >
            {downloading ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <Zap className="w-4 h-4" />
            )}
            {t("media.quickDownload", {
              quality: qualityLabels[defaultMediaQuality] ?? t("media.quality.bestShort"),
            })}
          </button>
        </div>

        {error && (
          <div className="text-[12.5px] text-[#EF4444] bg-[#EF4444]/10 border border-[#EF4444]/30 rounded-lg px-3.5 py-2.5">
            {error}
          </div>
        )}
      </div>

      {/* Media Info / Playlist Selector */}
      {mediaInfo && (
        <div className="rounded-2xl bg-[#161B26] border border-[#232B3B] p-5 space-y-4">
          <div className="flex gap-4">
            {mediaInfo.thumbnail && !mediaInfo.is_playlist && (
              <img
                src={mediaInfo.thumbnail}
                alt={mediaInfo.title}
                className="w-44 h-26 object-cover rounded-xl border border-[#232B3B] shrink-0 bg-[#0B0D12]"
              />
            )}
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                {mediaInfo.is_playlist && (
                  <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#3B82F6]/20 text-[#38BDF8] text-[11px] font-medium">
                    <ListVideo className="w-3.5 h-3.5" />
                    {t("media.playlistBadge", { count: mediaInfo.playlist_entries.length })}
                  </span>
                )}
                <h2 className="text-[15px] font-semibold text-[#F3F4F6] line-clamp-2">
                  {mediaInfo.title}
                </h2>
              </div>
              <div className="mt-1.5 flex items-center gap-3 text-[12px] text-[#9CA3AF]">
                {mediaInfo.uploader && <span>{mediaInfo.uploader}</span>}
                {mediaInfo.duration && (
                  <span className="font-tabular">
                    {t("media.duration", { duration: formatDuration(mediaInfo.duration) })}
                  </span>
                )}
              </div>

              {/* Mode & Subtitles Bar */}
              <div className="mt-3 flex flex-wrap items-center gap-2">
                <button
                  onClick={() => {
                    setMode("video");
                    setSelectedFormatId("best");
                  }}
                  className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[12px] font-medium border cursor-pointer ${
                    mode === "video"
                      ? "bg-[#3B82F6]/20 border-[#3B82F6] text-[#F3F4F6]"
                      : "bg-[#11151E] border-[#232B3B] text-[#9CA3AF]"
                  }`}
                >
                  <Film className="w-3.5 h-3.5" />
                  {t("media.modeVideo")}
                </button>
                <button
                  onClick={() => {
                    setMode("audio");
                    setSelectedFormatId("bestaudio");
                  }}
                  className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[12px] font-medium border cursor-pointer ${
                    mode === "audio"
                      ? "bg-[#06B6D4]/20 border-[#06B6D4] text-[#F3F4F6]"
                      : "bg-[#11151E] border-[#232B3B] text-[#9CA3AF]"
                  }`}
                >
                  <Music className="w-3.5 h-3.5" />
                  {t("media.modeAudio")}
                </button>

                {mode === "audio" ? (
                  <select
                    value={audioFormat}
                    onChange={(e) => setAudioFormat(e.target.value as "mp3" | "m4a")}
                    className="px-2.5 py-1.5 rounded-lg bg-[#0B0D12] border border-[#232B3B] text-[12px] text-[#F3F4F6]"
                  >
                    <option value="mp3">MP3</option>
                    <option value="m4a">M4A</option>
                  </select>
                ) : (
                  <div className="flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[#11151E] border border-[#232B3B] text-[12px]">
                    <Subtitles className="w-3.5 h-3.5 text-[#06B6D4]" />
                    <select
                      value={subtitles}
                      onChange={(e) =>
                        setSubtitles(e.target.value as "none" | "srt" | "embed")
                      }
                      className="bg-transparent text-[#F3F4F6] focus:outline-none cursor-pointer"
                    >
                      <option value="none" className="bg-[#161B26]">
                        {t("media.subNone")}
                      </option>
                      <option value="srt" className="bg-[#161B26]">
                        {t("media.subSrt")}
                      </option>
                      <option value="embed" className="bg-[#161B26]">
                        {t("media.subEmbed")}
                      </option>
                    </select>
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Playlist Checklist OR Single-Video Formats Grid */}
          {mediaInfo.is_playlist ? (
            <div className="space-y-2.5">
              <div className="flex items-center justify-between text-[12px]">
                <span className="text-[#9CA3AF]">
                  {t("media.selectedCount")}{" "}
                  <strong className="text-[#F3F4F6]">{selectedPlaylistIds.size}</strong> /{" "}
                  {mediaInfo.playlist_entries.length} {t("media.videosUnit")}
                </span>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() =>
                      setSelectedPlaylistIds(
                        new Set(mediaInfo.playlist_entries.map((e) => e.id))
                      )
                    }
                    className="text-[#06B6D4] hover:underline cursor-pointer"
                  >
                    {t("media.selectAll")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setSelectedPlaylistIds(new Set())}
                    className="text-[#9CA3AF] hover:underline cursor-pointer"
                  >
                    {t("media.clear")}
                  </button>
                </div>
              </div>
              <div className="max-h-60 overflow-y-auto space-y-1.5 pr-1">
                {mediaInfo.playlist_entries.map((entry, idx) => {
                  const checked = selectedPlaylistIds.has(entry.id);
                  return (
                    <label
                      key={entry.id}
                      className={`flex items-center justify-between gap-3 px-3 py-2 rounded-xl border cursor-pointer transition-colors ${
                        checked
                          ? "bg-[#1D2433] border-[#3B82F6]/60"
                          : "bg-[#11151E] border-[#232B3B]"
                      }`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() => togglePlaylistItem(entry.id)}
                          className="w-4 h-4 accent-[#3B82F6]"
                        />
                        <span className="font-tabular text-[11px] text-[#6B7280] w-6">
                          {idx + 1}.
                        </span>
                        <span className="text-[12.5px] text-[#F3F4F6] truncate">
                          {entry.title}
                        </span>
                      </div>
                      {entry.duration && (
                        <span className="font-tabular text-[11px] text-[#9CA3AF] shrink-0">
                          {formatDuration(entry.duration)}
                        </span>
                      )}
                    </label>
                  );
                })}
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2 max-h-60 overflow-y-auto pr-1">
              <button
                onClick={() =>
                  setSelectedFormatId(mode === "audio" ? "bestaudio" : "best")
                }
                className={`text-left p-3 rounded-xl border transition-colors cursor-pointer ${
                  selectedFormatId === "best" || selectedFormatId === "bestaudio"
                    ? "bg-[#1D2433] border-[#06B6D4]"
                    : "bg-[#11151E] border-[#232B3B] hover:border-[#334155]"
                }`}
              >
                <div className="text-[13px] font-semibold text-[#F3F4F6]">
                  {mode === "audio" ? t("media.bestAudio") : t("media.bestVideoAudio")}
                </div>
                <div className="text-[11px] text-[#9CA3AF] mt-0.5">
                  {t("media.autoMerge")}
                </div>
              </button>

              {filteredFormats.slice(0, 18).map((fmt) => (
                <button
                  key={fmt.format_id}
                  onClick={() => setSelectedFormatId(fmt.format_id)}
                  className={`text-left p-3 rounded-xl border transition-colors cursor-pointer ${
                    selectedFormatId === fmt.format_id
                      ? "bg-[#1D2433] border-[#3B82F6]"
                      : "bg-[#11151E] border-[#232B3B] hover:border-[#334155]"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span className="text-[13px] font-semibold text-[#F3F4F6]">
                      {fmt.resolution}
                    </span>
                    <span className="font-tabular text-[11px] px-1.5 py-0.5 rounded bg-[#0B0D12] text-[#06B6D4] uppercase">
                      {fmt.ext}
                    </span>
                  </div>
                  <div className="mt-1 flex items-center justify-between text-[11px] font-tabular text-[#9CA3AF]">
                    <span>
                      {fmt.fps ? `${Math.round(fmt.fps)}fps` : fmt.format_note ?? fmt.format_id}
                    </span>
                    <span>{fmt.filesize ? formatBytes(fmt.filesize) : "--"}</span>
                  </div>
                </button>
              ))}
            </div>
          )}

          {/* Save Dir + Download Button */}
          <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 pt-3 border-t border-[#232B3B]">
            <div className="flex items-center gap-2 flex-1 min-w-0">
              <span className="text-[12px] text-[#9CA3AF] shrink-0">{t("media.saveLocation")}</span>
              <input
                type="text"
                value={saveDir}
                onChange={(e) => setSaveDir(e.target.value)}
                placeholder={t("media.defaultFolderPlaceholder")}
                className="flex-1 min-w-0 px-3 py-2 text-[12px] font-mono rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6]"
              />
              <button
                type="button"
                onClick={handleBrowse}
                title={t("add.chooseFolder")}
                className="px-3 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[#9CA3AF] hover:text-[#F3F4F6] flex items-center gap-1.5 text-[12px] shrink-0 cursor-pointer"
              >
                <FolderOpen className="w-4 h-4 text-[#06B6D4]" />
                {t("media.choose")}
              </button>
            </div>
            <button
              onClick={handleDownload}
              disabled={downloading}
              className="flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl accent-gradient accent-gradient-hover text-white text-[13px] font-medium shadow-md shadow-[#3B82F6]/25 disabled:opacity-50 shrink-0 cursor-pointer"
            >
              {downloading ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Download className="w-4 h-4" />
              )}
              {mediaInfo.is_playlist
                ? t("media.downloadSelected", { count: selectedPlaylistIds.size })
                : t("media.downloadAndMerge")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
