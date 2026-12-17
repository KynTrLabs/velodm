import React, { useEffect, useState } from "react";
import {
  AlertCircle,
  Download,
  FolderOpen,
  ListPlus,
  Loader2,
  Search,
  ShieldCheck,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { categoryLabel, formatBytes } from "../lib/format";
import { useI18n } from "../lib/i18n";
import type {
  AppSettings,
  Category,
  DownloadHeaders,
  ProbeResult,
} from "../types/download";

interface AddDownloadModalProps {
  initialUrl?: string;
  initialFilename?: string | null;
  initialHeaders?: DownloadHeaders | null;
  settings: AppSettings;
  onClose: () => void;
  onAdded: (taskId: string) => void;
}

const CATEGORIES: Category[] = [
  "downloads",
  "videos",
  "music",
  "archives",
  "programs",
  "documents",
];

export const AddDownloadModal: React.FC<AddDownloadModalProps> = ({
  initialUrl = "",
  initialFilename,
  initialHeaders,
  settings,
  onClose,
  onAdded,
}) => {
  const { lang, t } = useI18n();
  const [url, setUrl] = useState(initialUrl);
  const [filename, setFilename] = useState(initialFilename ?? "");
  const [category, setCategory] = useState<Category>("downloads");
  const [saveDir, setSaveDir] = useState(settings.default_download_dir);
  const [segments, setSegments] = useState(settings.default_segments);
  const [probing, setProbing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [probeInfo, setProbeInfo] = useState<ProbeResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const runProbe = async (targetUrl: string) => {
    const trimmed = targetUrl.trim();
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      return;
    }
    setProbing(true);
    setError(null);
    try {
      const info = await api.probeUrl(trimmed, initialHeaders);
      setProbeInfo(info);
      if (!filename || filename === initialFilename) {
        setFilename(info.filename);
      }
      setCategory(info.suggested_category);
    } catch (err) {
      setError(String(err));
    } finally {
      setProbing(false);
    }
  };

  useEffect(() => {
    if (initialUrl) {
      runProbe(initialUrl);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialUrl]);

  const handleBrowse = async () => {
    const picked = await api.pickFolder(saveDir);
    if (picked) setSaveDir(picked);
  };

  const handleSubmit = async (startImmediately: boolean) => {
    const trimmed = url.trim();
    if (!trimmed) {
      setError(t("add.urlError"));
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const task = await api.addDownload({
        url: trimmed,
        filename: filename.trim() || null,
        save_dir: saveDir.trim() || null,
        category,
        segments_count: segments,
        speed_limit_bps: 0,
        headers: initialHeaders ?? null,
        start_immediately: startImmediately,
      });
      onAdded(task.id);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-xs flex items-center justify-center p-4 velo-modal-backdrop">
      <div className="w-full max-w-lg rounded-2xl bg-[#161B26] border border-[#232B3B] shadow-2xl overflow-hidden velo-modal-card">
        {/* Header */}
        <div className="px-5 py-3.5 bg-[#11151E] border-b border-[#232B3B] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <div className="w-7 h-7 rounded-lg accent-gradient flex items-center justify-center">
              <Download className="w-3.5 h-3.5 text-white" />
            </div>
            <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
              {t("add.title")}
            </h2>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-[#1D2433] text-[#6B7280] hover:text-[#F3F4F6] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4">
          {/* URL Field */}
          <div>
            <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
              {t("add.urlLabel")}
            </label>
            <div className="flex gap-2">
              <input
                type="url"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                onBlur={() => {
                  if (url && !probeInfo) runProbe(url);
                }}
                placeholder={t("add.urlPlaceholder")}
                autoFocus
                className="flex-1 px-3 py-2 text-[13px] rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6] placeholder:text-[#6B7280]"
              />
              <button
                type="button"
                onClick={() => runProbe(url)}
                disabled={probing || !url.trim()}
                className="px-3 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[12px] font-medium text-[#F3F4F6] flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
              >
                {probing ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-[#06B6D4]" />
                ) : (
                  <Search className="w-3.5 h-3.5 text-[#06B6D4]" />
                )}
                {t("add.probe")}
              </button>
            </div>
          </div>

          {/* Probe Result Summary */}
          {probeInfo && (
            <div className="rounded-xl bg-[#11151E] border border-[#232B3B] px-3.5 py-2.5 flex items-center justify-between text-[12px]">
              <div className="flex items-center gap-2">
                <span className="text-[#9CA3AF]">{t("add.size")}</span>
                <span className="font-tabular font-semibold text-[#F3F4F6]">
                  {probeInfo.total_bytes > 0
                    ? formatBytes(probeInfo.total_bytes)
                    : t("list.unknownSize")}
                </span>
              </div>
              <div className="flex items-center gap-2">
                {probeInfo.accept_ranges ? (
                  <span className="inline-flex items-center gap-1 text-[#10B981]">
                    <ShieldCheck className="w-3.5 h-3.5" />
                    {t("add.multiSegmentResume")}
                  </span>
                ) : (
                  <span className="text-[#F59E0B]">{t("add.singleConnection")}</span>
                )}
              </div>
            </div>
          )}

          {/* Filename & Category */}
          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
                {t("add.filenameLabel")}
              </label>
              <input
                type="text"
                value={filename}
                onChange={(e) => setFilename(e.target.value)}
                placeholder={t("add.filenamePlaceholder")}
                className="w-full px-3 py-2 text-[13px] rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6]"
              />
            </div>
            <div>
              <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
                {t("add.categoryLabel")}
              </label>
              <select
                value={category}
                onChange={(e) => setCategory(e.target.value as Category)}
                className="w-full px-2.5 py-2 text-[13px] rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6]"
              >
                {CATEGORIES.map((c) => (
                  <option key={c} value={c} className="bg-[#161B26]">
                    {categoryLabel(c, lang)}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Save Directory */}
          <div>
            <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
              {t("add.saveDirLabel")}
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={saveDir}
                onChange={(e) => setSaveDir(e.target.value)}
                className="flex-1 px-3 py-2 text-[12.5px] font-mono rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6]"
              />
              <button
                type="button"
                onClick={handleBrowse}
                className="px-3 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[#9CA3AF] hover:text-[#F3F4F6] cursor-pointer"
                title={t("add.chooseFolder")}
              >
                <FolderOpen className="w-4 h-4" />
              </button>
            </div>
          </div>

          {/* Segments Slider */}
          <div>
            <div className="flex items-center justify-between text-[12px] mb-1">
              <span className="font-medium text-[#9CA3AF]">{t("add.segmentsLabel")}</span>
              <span className="font-tabular font-semibold text-[#06B6D4]">
                {t("add.connections", { count: segments })}
              </span>
            </div>
            <input
              type="range"
              min={1}
              max={16}
              value={segments}
              onChange={(e) => setSegments(Number(e.target.value))}
              className="w-full accent-[#3B82F6] cursor-pointer"
            />
          </div>

          {/* Browser Session Indicator */}
          {initialHeaders && (initialHeaders.cookie || initialHeaders.referer) && (
            <div className="text-[11px] text-[#06B6D4] bg-[#06B6D4]/10 border border-[#06B6D4]/25 rounded-lg px-3 py-2">
              {t("add.browserSession")}
            </div>
          )}

          {/* Error Banner */}
          {error && (
            <div className="flex items-start gap-2 text-[12px] text-[#EF4444] bg-[#EF4444]/10 border border-[#EF4444]/30 rounded-lg px-3 py-2">
              <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
              <span>{error}</span>
            </div>
          )}
        </div>

        {/* Footer Buttons */}
        <div className="px-5 py-3.5 bg-[#11151E] border-t border-[#232B3B] flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg text-[13px] font-medium text-[#9CA3AF] hover:text-[#F3F4F6] hover:bg-[#1D2433] cursor-pointer"
          >
            {t("add.cancel")}
          </button>
          <button
            type="button"
            disabled={submitting || !url.trim()}
            onClick={() => handleSubmit(false)}
            className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[13px] font-medium text-[#F3F4F6] disabled:opacity-50 cursor-pointer"
          >
            <ListPlus className="w-4 h-4 text-[#F59E0B]" />
            {t("add.addToQueue")}
          </button>
          <button
            type="button"
            disabled={submitting || !url.trim()}
            onClick={() => handleSubmit(true)}
            className="flex items-center gap-1.5 px-4 py-2 rounded-lg accent-gradient accent-gradient-hover text-white text-[13px] font-medium shadow-md shadow-[#3B82F6]/25 disabled:opacity-50 cursor-pointer"
          >
            {submitting ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <Download className="w-4 h-4" />
            )}
            {t("add.downloadNow")}
          </button>
        </div>
      </div>
    </div>
  );
};
