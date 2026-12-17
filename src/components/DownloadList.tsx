import React from "react";
import {
  Archive,
  CheckCircle2,
  ExternalLink,
  File,
  FileText,
  Film,
  FolderOpen,
  Music,
  Package,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  Trash2,
  XCircle,
} from "lucide-react";
import type { Category, DownloadStatus, DownloadTask } from "../types/download";
import {
  calcPercent,
  formatBytes,
  formatEta,
  formatSpeed,
  statusLabel,
} from "../lib/format";
import { useI18n } from "../lib/i18n";

interface DownloadListProps {
  tasks: DownloadTask[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onPause: (id: string) => void;
  onResume: (id: string) => void;
  onRequestDelete: (task: DownloadTask) => void;
  onRequestRefreshUrl: (task: DownloadTask) => void;
  onOpenFile: (path: string) => void;
  onOpenFolder: (path: string) => void;
}

function CategoryIcon({ category }: { category: Category }) {
  const cls = "w-4 h-4 text-[#9CA3AF]";
  switch (category) {
    case "videos":
      return <Film className={cls} />;
    case "music":
      return <Music className={cls} />;
    case "archives":
      return <Archive className={cls} />;
    case "programs":
      return <Package className={cls} />;
    case "documents":
      return <FileText className={cls} />;
    default:
      return <File className={cls} />;
  }
}

function StatusBadge({ status }: { status: DownloadStatus }) {
  const { lang } = useI18n();
  const styles: Record<DownloadStatus, string> = {
    downloading: "bg-[#3B82F6]/15 text-[#38BDF8] border-[#3B82F6]/30",
    merging: "bg-[#06B6D4]/15 text-[#22D3EE] border-[#06B6D4]/30",
    queued: "bg-[#F59E0B]/10 text-[#F59E0B] border-[#F59E0B]/25",
    paused: "bg-[#F59E0B]/15 text-[#FBBF24] border-[#F59E0B]/30",
    completed: "bg-[#10B981]/15 text-[#10B981] border-[#10B981]/30",
    error: "bg-[#EF4444]/15 text-[#EF4444] border-[#EF4444]/30",
    cancelled: "bg-[#6B7280]/15 text-[#9CA3AF] border-[#6B7280]/30",
  };
  return (
    <span
      className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium border ${styles[status]}`}
    >
      {status === "downloading" && (
        <span className="w-1.5 h-1.5 rounded-full bg-[#38BDF8] velo-live-dot" />
      )}
      {status === "completed" && <CheckCircle2 className="w-3 h-3" />}
      {status === "error" && <XCircle className="w-3 h-3" />}
      {statusLabel(status, lang)}
    </span>
  );
}

export const DownloadList: React.FC<DownloadListProps> = ({
  tasks,
  selectedId,
  onSelect,
  onPause,
  onResume,
  onRequestDelete,
  onRequestRefreshUrl,
  onOpenFile,
  onOpenFolder,
}) => {
  const { lang, t } = useI18n();

  if (tasks.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center text-center p-10 select-none">
        <div className="w-14 h-14 rounded-2xl bg-[#161B26] border border-[#232B3B] flex items-center justify-center mb-4">
          <FolderOpen className="w-6 h-6 text-[#6B7280]" />
        </div>
        <h3 className="text-[15px] font-semibold text-[#F3F4F6] mb-1">
          {t("list.emptyTitle")}
        </h3>
        <p className="text-[13px] text-[#6B7280] max-w-sm">
          {t("list.emptyDescBefore")}
          <span className="text-[#9CA3AF]">{t("list.emptyDescAction")}</span>
          {t("list.emptyDescAfter")}
        </p>
      </div>
    );
  }

  return (
    <div className="flex-1 overflow-y-auto px-5 py-3 space-y-1.5">
      {tasks.map((task) => {
        const isSelected = task.id === selectedId;
        const pct =
          task.status === "completed"
            ? 100
            : calcPercent(task.downloaded_bytes, task.total_bytes);

        const barColor =
          task.status === "completed"
            ? "bg-[#10B981]"
            : task.status === "paused" || task.status === "queued"
              ? "bg-[#F59E0B]"
              : task.status === "error" || task.status === "cancelled"
                ? "bg-[#EF4444]"
                : "accent-gradient";

        return (
          <div
            key={task.id}
            onClick={() => onSelect(task.id)}
            className={`group velo-task-card rounded-xl px-4 py-3 border cursor-pointer ${
              isSelected
                ? "bg-[#1D2433] border-[#38BDF8]/45 shadow-md shadow-black/30"
                : "bg-[#161B26] hover:bg-[#1D2433]/85 border-[#232B3B]"
            }`}
          >
            <div className="flex items-center justify-between gap-4">
              {/* Left: Icon + File Info */}
              <div className="flex items-center gap-3 min-w-0 flex-1">
                <div className="w-9 h-9 rounded-lg bg-[#11151E] border border-[#232B3B] flex items-center justify-center shrink-0">
                  <CategoryIcon category={task.category} />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span
                      className="text-[13.5px] font-medium text-[#F3F4F6] truncate"
                      title={task.filename}
                    >
                      {task.filename}
                    </span>
                    <StatusBadge status={task.status} />
                    {task.segments_count > 1 && (
                      <span className="font-tabular text-[10px] px-1.5 py-0.5 rounded bg-[#11151E] border border-[#232B3B] text-[#9CA3AF]">
                        {task.segments_count}x
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-3 mt-1 text-[11.5px] text-[#9CA3AF] font-tabular">
                    <span>
                      {formatBytes(task.downloaded_bytes)} /{" "}
                      {task.total_bytes > 0 ? formatBytes(task.total_bytes) : t("list.unknownSize")}
                    </span>
                    <span>•</span>
                    <span className="text-[#F3F4F6]">{pct.toFixed(1)}%</span>
                    {task.status === "downloading" && (
                      <>
                        <span>•</span>
                        <span className="text-[#06B6D4]">{formatSpeed(task.speed_bps)}</span>
                        <span>•</span>
                        <span>ETA {formatEta(task.eta_seconds, lang)}</span>
                      </>
                    )}
                    {task.error_message && (
                      <span className="text-[#EF4444] truncate max-w-xs" title={task.error_message}>
                        {task.error_message}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {/* Right: Quick Action Buttons */}
              <div
                className="flex items-center gap-1 shrink-0"
                onClick={(e) => e.stopPropagation()}
              >
                {task.status === "downloading" && (
                  <button
                    onClick={() => onPause(task.id)}
                    title={t("list.pause")}
                    className="p-1.5 rounded-lg bg-[#11151E] hover:bg-[#232B3B] text-[#F59E0B] transition-colors cursor-pointer"
                  >
                    <Pause className="w-3.5 h-3.5" />
                  </button>
                )}
                {(task.status === "paused" ||
                  task.status === "queued" ||
                  task.status === "error") && (
                  <button
                    onClick={() => onResume(task.id)}
                    title={task.status === "error" ? t("list.retry") : t("list.resume")}
                    className="p-1.5 rounded-lg bg-[#11151E] hover:bg-[#232B3B] text-[#10B981] transition-colors cursor-pointer"
                  >
                    {task.status === "error" ? (
                      <RotateCcw className="w-3.5 h-3.5" />
                    ) : (
                      <Play className="w-3.5 h-3.5" />
                    )}
                  </button>
                )}
                {(task.status === "paused" || task.status === "error") && (
                  <button
                    onClick={() => onRequestRefreshUrl(task)}
                    title={t("list.refreshUrl")}
                    className="p-1.5 rounded-lg bg-[#11151E] hover:bg-[#232B3B] text-[#06B6D4] transition-colors cursor-pointer"
                  >
                    <RefreshCw className="w-3.5 h-3.5" />
                  </button>
                )}
                {task.status === "completed" && (
                  <>
                    <button
                      onClick={() => onOpenFile(task.file_path)}
                      title={
                        task.category === "videos" || task.category === "music"
                          ? t("list.play")
                          : t("list.openFile")
                      }
                      className={`p-1.5 rounded-lg bg-[#11151E] hover:bg-[#232B3B] transition-colors cursor-pointer ${
                        task.category === "videos" || task.category === "music"
                          ? "text-[#10B981]"
                          : "text-[#3B82F6]"
                      }`}
                    >
                      {task.category === "videos" || task.category === "music" ? (
                        <Play className="w-3.5 h-3.5 fill-current" />
                      ) : (
                        <ExternalLink className="w-3.5 h-3.5" />
                      )}
                    </button>
                    <button
                      onClick={() => onOpenFolder(task.file_path)}
                      title={t("list.showInFolder")}
                      className="p-1.5 rounded-lg bg-[#11151E] hover:bg-[#232B3B] text-[#9CA3AF] hover:text-[#F3F4F6] transition-colors cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5" />
                    </button>
                  </>
                )}
                <button
                  onClick={() => onRequestDelete(task)}
                  title={t("list.delete")}
                  className="p-1.5 rounded-lg bg-[#11151E] hover:bg-[#EF4444]/20 text-[#6B7280] hover:text-[#EF4444] transition-colors cursor-pointer"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            {/* Thin Sleek Progress Bar */}
            <div className="mt-2.5 h-1.5 w-full rounded-full bg-[#0B0D12] overflow-hidden">
              <div
                className={`h-full rounded-full transition-all duration-200 ${barColor} ${
                  task.status === "downloading" || task.status === "merging"
                    ? "velo-progress-shimmer"
                    : ""
                }`}
                style={{ width: `${pct}%` }}
              />
            </div>
          </div>
        );
      })}
    </div>
  );
};
