import React from "react";
import {
  Activity,
  Archive,
  CheckCircle2,
  Clock,
  FileText,
  Film,
  Folder,
  Gauge,
  LayoutGrid,
  Music,
  Package,
  Settings,
  Youtube,
} from "lucide-react";
import type { DownloadTask, SidebarFilter } from "../types/download";
import { formatSpeed } from "../lib/format";
import { useI18n } from "../lib/i18n";
import veloIcon from "../assets/velodm-icon.png";

interface SidebarProps {
  activeFilter: SidebarFilter;
  onSelectFilter: (filter: SidebarFilter) => void;
  tasks: DownloadTask[];
  globalSpeedBps: number;
  speedLimitBps: number;
  onOpenSettings: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeFilter,
  onSelectFilter,
  tasks,
  globalSpeedBps,
  speedLimitBps,
  onOpenSettings,
}) => {
  const { t } = useI18n();
  const countBy = (fn: (t: DownloadTask) => boolean) => tasks.filter(fn).length;

  const overview: {
    id: SidebarFilter;
    label: string;
    icon: React.ReactNode;
    count: number;
  }[] = [
    {
      id: "all",
      label: t("sidebar.all"),
      icon: <LayoutGrid className="w-4 h-4" />,
      count: tasks.length,
    },
    {
      id: "active",
      label: t("sidebar.active"),
      icon: <Activity className="w-4 h-4" />,
      count: countBy(
        (t) =>
          t.status === "downloading" ||
          t.status === "merging" ||
          t.status === "queued" ||
          t.status === "paused"
      ),
    },
    {
      id: "completed",
      label: t("sidebar.completed"),
      icon: <CheckCircle2 className="w-4 h-4" />,
      count: countBy((t) => t.status === "completed"),
    },
  ];

  const categories: {
    id: SidebarFilter;
    label: string;
    icon: React.ReactNode;
    count: number;
  }[] = [
    {
      id: "videos",
      label: t("sidebar.cat.videos"),
      icon: <Film className="w-4 h-4" />,
      count: countBy((t) => t.category === "videos"),
    },
    {
      id: "music",
      label: t("sidebar.cat.music"),
      icon: <Music className="w-4 h-4" />,
      count: countBy((t) => t.category === "music"),
    },
    {
      id: "archives",
      label: t("sidebar.cat.archives"),
      icon: <Archive className="w-4 h-4" />,
      count: countBy((t) => t.category === "archives"),
    },
    {
      id: "programs",
      label: t("sidebar.cat.programs"),
      icon: <Package className="w-4 h-4" />,
      count: countBy((t) => t.category === "programs"),
    },
    {
      id: "documents",
      label: t("sidebar.cat.documents"),
      icon: <FileText className="w-4 h-4" />,
      count: countBy((t) => t.category === "documents"),
    },
    {
      id: "downloads",
      label: t("sidebar.cat.other"),
      icon: <Folder className="w-4 h-4" />,
      count: countBy((t) => t.category === "downloads"),
    },
  ];

  const tools: { id: SidebarFilter; label: string; icon: React.ReactNode }[] = [
    { id: "media", label: t("sidebar.tool.media"), icon: <Youtube className="w-4 h-4" /> },
    { id: "scheduler", label: t("sidebar.tool.scheduler"), icon: <Clock className="w-4 h-4" /> },
  ];

  const activeCount = countBy((t) => t.status === "downloading");

  const renderNavItem = (item: {
    id: SidebarFilter;
    label: string;
    icon: React.ReactNode;
    count?: number;
  }) => {
    const isActive = activeFilter === item.id;
    return (
      <button
        key={item.id}
        onClick={() => onSelectFilter(item.id)}
        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[13px] font-medium transition-colors cursor-pointer ${
          isActive
            ? "bg-[#1D2433] text-[#F3F4F6] border border-[#334155]/80 shadow-sm"
            : "text-[#9CA3AF] hover:bg-[#161B26] hover:text-[#F3F4F6] border border-transparent"
        }`}
      >
        <span className="flex items-center gap-2.5">
          <span className={isActive ? "text-[#06B6D4]" : "text-[#6B7280]"}>
            {item.icon}
          </span>
          {item.label}
        </span>
        {item.count !== undefined && item.count > 0 && (
          <span
            className={`font-tabular text-[11px] px-1.5 py-0.5 rounded-md ${
              isActive
                ? "bg-[#3B82F6]/20 text-[#06B6D4]"
                : "bg-[#161B26] text-[#6B7280]"
            }`}
          >
            {item.count}
          </span>
        )}
      </button>
    );
  };

  return (
    <aside className="w-60 shrink-0 bg-[#11151E] border-r border-[#232B3B] flex flex-col select-none">
      {/* Brand Header */}
      <div className="h-14 px-4 flex items-center gap-2.5 border-b border-[#232B3B]">
        <img
          src={veloIcon}
          alt="VeloDM"
          className="w-8 h-8 rounded-lg shadow-lg shadow-[#3B82F6]/25 ring-1 ring-white/10"
        />
        <div className="flex flex-col leading-tight">
          <span className="text-[15px] font-semibold tracking-tight text-[#F3F4F6]">
            VeloDM
          </span>
          <span className="text-[11px] text-[#6B7280] font-medium">
            {t("sidebar.engine")}
          </span>
        </div>
      </div>

      {/* Navigation */}
      <div className="flex-1 overflow-y-auto px-2.5 py-3 space-y-4">
        <div>
          <div className="px-2.5 mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#6B7280]">
            {t("sidebar.section.downloads")}
          </div>
          <nav className="space-y-0.5">{overview.map(renderNavItem)}</nav>
        </div>

        <div>
          <div className="px-2.5 mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#6B7280]">
            {t("sidebar.section.categories")}
          </div>
          <nav className="space-y-0.5">{categories.map(renderNavItem)}</nav>
        </div>

        <div>
          <div className="px-2.5 mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#6B7280]">
            {t("sidebar.section.tools")}
          </div>
          <nav className="space-y-0.5">{tools.map(renderNavItem)}</nav>
        </div>
      </div>

      {/* Live Global Speed Card & Settings */}
      <div className="p-3 border-t border-[#232B3B] space-y-2.5">
        <div className="rounded-lg bg-[#161B26] border border-[#232B3B] p-2.5">
          <div className="flex items-center justify-between text-[11px] text-[#9CA3AF] mb-1">
            <span className="flex items-center gap-1.5">
              {activeCount > 0 ? (
                <span className="w-2 h-2 rounded-full bg-[#06B6D4] velo-live-dot" />
              ) : (
                <Gauge className="w-3.5 h-3.5 text-[#06B6D4]" />
              )}
              {t("sidebar.totalSpeed")}
            </span>
            <span className="font-tabular text-[#6B7280]">
              {t("sidebar.activeCount", { count: activeCount })}
            </span>
          </div>
          <div className="font-tabular text-[15px] font-semibold text-[#F3F4F6]">
            {formatSpeed(globalSpeedBps)}
          </div>
          {speedLimitBps > 0 && (
            <div className="mt-1 text-[11px] text-[#F59E0B] font-tabular">
              {t("sidebar.limit", { speed: formatSpeed(speedLimitBps) })}
            </div>
          )}
        </div>

        <button
          onClick={onOpenSettings}
          className="w-full flex items-center justify-center gap-2 px-3 py-2 rounded-lg bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] hover:border-[#334155] text-[13px] font-medium text-[#9CA3AF] hover:text-[#F3F4F6] transition-colors cursor-pointer"
        >
          <Settings className="w-4 h-4" />
          {t("sidebar.settings")}
        </button>
      </div>
    </aside>
  );
};
