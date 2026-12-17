import React from "react";
import { Activity, FolderOpen, Layers, Link2, RefreshCw, ShieldCheck, X } from "lucide-react";
import type { DownloadTask } from "../types/download";
import { calcPercent, formatBytes, formatEta, formatSpeed } from "../lib/format";
import { useI18n } from "../lib/i18n";

interface DownloadDetailPanelProps {
  task: DownloadTask;
  speedHistory: number[];
  onClose: () => void;
  onSetTaskSpeedLimit: (id: string, bps: number) => void;
  onRequestRefreshUrl: (task: DownloadTask) => void;
  onOpenFolder: (path: string) => void;
}

export const DownloadDetailPanel: React.FC<DownloadDetailPanelProps> = ({
  task,
  speedHistory,
  onClose,
  onSetTaskSpeedLimit,
  onRequestRefreshUrl,
  onOpenFolder,
}) => {
  const { lang, t } = useI18n();

  const taskSpeedOptions = [
    { label: t("topbar.speedUnlimited"), bps: 0 },
    { label: "512 KB/s", bps: 512 * 1024 },
    { label: "1 MB/s", bps: 1024 * 1024 },
    { label: "2 MB/s", bps: 2 * 1024 * 1024 },
    { label: "5 MB/s", bps: 5 * 1024 * 1024 },
    { label: "10 MB/s", bps: 10 * 1024 * 1024 },
  ];
  // Build SVG Sparkline path from last 60 speed samples
  const samples = speedHistory.length > 0 ? speedHistory : [0];
  const maxVal = Math.max(...samples, 1024 * 100); // min 100 KB/s scale
  const width = 320;
  const height = 64;
  const stepX = samples.length > 1 ? width / (samples.length - 1) : width;

  const points = samples.map((val, idx) => {
    const x = idx * stepX;
    const y = height - (val / maxVal) * (height - 8) - 4;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const linePath = points.length > 1 ? `M ${points.join(" L ")}` : `M 0,${height - 4} L ${width},${height - 4}`;
  const areaPath = `${linePath} L ${width},${height} L 0,${height} Z`;

  const peakSpeed = Math.max(...samples, 0);

  return (
    <section className="shrink-0 bg-[#11151E] border-t border-[#232B3B] px-5 py-3.5 velo-panel-enter">
      {/* Header Row */}
      <div className="flex items-center justify-between gap-4 mb-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <Layers className="w-4 h-4 text-[#06B6D4] shrink-0" />
          <h3 className="text-[13px] font-semibold text-[#F3F4F6] truncate">
            {task.filename}
          </h3>
          {task.accept_ranges && (
            <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-[#10B981]/10 border border-[#10B981]/25 text-[10px] font-medium text-[#10B981] shrink-0">
              <ShieldCheck className="w-3 h-3" />
              {t("detail.resumeSupported")}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {(task.status === "paused" || task.status === "error") && (
            <button
              onClick={() => onRequestRefreshUrl(task)}
              className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] text-[11px] font-medium text-[#06B6D4] cursor-pointer"
              title={t("detail.refreshUrlTitle")}
            >
              <RefreshCw className="w-3 h-3" />
              {t("detail.refreshUrl")}
            </button>
          )}
          <div className="flex items-center gap-1.5 px-2 py-1 rounded-md bg-[#161B26] border border-[#232B3B] text-[11px]">
            <span className="text-[#9CA3AF]">{t("detail.taskLimit")}</span>
            <select
              value={task.speed_limit_bps}
              onChange={(e) => onSetTaskSpeedLimit(task.id, Number(e.target.value))}
              className="bg-transparent font-tabular text-[#F3F4F6] focus:outline-none cursor-pointer"
            >
              {taskSpeedOptions.map((o) => (
                <option key={o.bps} value={o.bps} className="bg-[#161B26]">
                  {o.label}
                </option>
              ))}
            </select>
          </div>
          <button
            onClick={() => onOpenFolder(task.file_path)}
            className="p-1.5 rounded-md bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] text-[#9CA3AF] hover:text-[#F3F4F6] cursor-pointer"
            title={t("detail.openFolder")}
          >
            <FolderOpen className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={onClose}
            className="p-1.5 rounded-md hover:bg-[#1D2433] text-[#6B7280] hover:text-[#F3F4F6] cursor-pointer"
            title={t("detail.closePanel")}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Main Grid: IDM Segmented Bar + Real-Time Sparkline */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        {/* Left 2 cols: IDM-Style Multi-Segment Visualizer */}
        <div className="lg:col-span-2 rounded-xl bg-[#161B26] border border-[#232B3B] p-3 flex flex-col justify-between">
          <div className="flex items-center justify-between text-[11.5px] mb-2">
            <span className="text-[#9CA3AF] font-medium">
              {t("detail.segmentDistribution", { count: task.segments.length })}
            </span>
            <span className="font-tabular text-[#9CA3AF]">
              {formatBytes(task.downloaded_bytes)} /{" "}
              {task.total_bytes > 0 ? formatBytes(task.total_bytes) : "--"} • ETA{" "}
              {formatEta(task.eta_seconds, lang)}
            </span>
          </div>

          {/* Unified Segmented Progress Bar (IDM style) */}
          <div className="flex items-center gap-1 h-4 w-full bg-[#0B0D12] p-0.5 rounded-md border border-[#232B3B]">
            {task.segments.map((seg) => {
              const segTotal =
                seg.end_byte >= seg.start_byte ? seg.end_byte - seg.start_byte + 1 : 0;
              const segPct =
                seg.status === "completed" || task.status === "completed"
                  ? 100
                  : calcPercent(seg.downloaded_bytes, segTotal);

              const fillClass =
                seg.status === "completed" || task.status === "completed"
                  ? "bg-[#10B981]"
                  : seg.status === "paused"
                    ? "bg-[#F59E0B]"
                    : seg.status === "error"
                      ? "bg-[#EF4444]"
                      : "accent-gradient";

              return (
                <div
                  key={seg.segment_index}
                  className="flex-1 h-full bg-[#161B26] rounded-[3px] overflow-hidden relative"
                  title={t("detail.segmentTooltip", {
                    index: seg.segment_index + 1,
                    downloaded: formatBytes(seg.downloaded_bytes),
                    total: formatBytes(segTotal),
                    pct: segPct.toFixed(1),
                  })}
                >
                  <div
                    className={`h-full transition-all duration-200 ${fillClass} ${
                      seg.status === "active" && task.status === "downloading"
                        ? "velo-progress-shimmer"
                        : ""
                    }`}
                    style={{ width: `${segPct}%` }}
                  />
                </div>
              );
            })}
          </div>

          {/* Compact Per-Segment Pills */}
          <div className="mt-2.5 grid grid-cols-4 sm:grid-cols-8 gap-1.5">
            {task.segments.map((seg) => {
              const segTotal =
                seg.end_byte >= seg.start_byte ? seg.end_byte - seg.start_byte + 1 : 0;
              const segPct =
                seg.status === "completed" || task.status === "completed"
                  ? 100
                  : calcPercent(seg.downloaded_bytes, segTotal);
              return (
                <div
                  key={seg.segment_index}
                  className="px-2 py-1 rounded bg-[#0B0D12] border border-[#232B3B]/80 flex items-center justify-between text-[10.5px] font-tabular"
                >
                  <span className="text-[#6B7280]">#{seg.segment_index + 1}</span>
                  <span
                    className={
                      segPct >= 100
                        ? "text-[#10B981]"
                        : seg.status === "error"
                          ? "text-[#EF4444]"
                          : "text-[#F3F4F6]"
                    }
                  >
                    {segPct.toFixed(0)}%
                  </span>
                </div>
              );
            })}
          </div>

          {/* URL & Save Path Footer */}
          <div className="mt-2.5 pt-2 border-t border-[#232B3B] flex items-center gap-2 text-[11px] text-[#6B7280] truncate">
            <Link2 className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate" title={task.url}>
              {task.url}
            </span>
          </div>
        </div>

        {/* Right 1 col: Real-Time Speed Sparkline */}
        <div className="rounded-xl bg-[#161B26] border border-[#232B3B] p-3 flex flex-col justify-between">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5 text-[11.5px] font-medium text-[#9CA3AF]">
              <Activity className="w-3.5 h-3.5 text-[#06B6D4]" />
              {t("detail.liveSpeedGraph")}
            </span>
            <span className="font-tabular text-[13px] font-semibold text-[#06B6D4]">
              {formatSpeed(task.speed_bps)}
            </span>
          </div>

          <div className="my-2 w-full h-16 overflow-hidden rounded-lg bg-[#0B0D12] border border-[#232B3B]/70">
            <svg
              viewBox={`0 0 ${width} ${height}`}
              preserveAspectRatio="none"
              className="w-full h-full"
            >
              <defs>
                <linearGradient id="veloSparkGrad" x1="0" y1="0" x2="1" y2="0">
                  <stop offset="0%" stopColor="#3B82F6" />
                  <stop offset="100%" stopColor="#06B6D4" />
                </linearGradient>
                <linearGradient id="veloSparkArea" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#06B6D4" stopOpacity="0.28" />
                  <stop offset="100%" stopColor="#3B82F6" stopOpacity="0.0" />
                </linearGradient>
              </defs>
              <path d={areaPath} fill="url(#veloSparkArea)" />
              <path
                d={linePath}
                fill="none"
                stroke="url(#veloSparkGrad)"
                strokeWidth="2"
                strokeLinejoin="round"
              />
            </svg>
          </div>

          <div className="flex items-center justify-between text-[11px] font-tabular text-[#6B7280]">
            <span>{t("detail.peak", { speed: formatSpeed(peakSpeed) })}</span>
            <span className="truncate max-w-[140px]" title={task.save_dir}>
              {task.save_dir}
            </span>
          </div>
        </div>
      </div>
    </section>
  );
};
