import React from "react";
import { Gauge, Globe, Pause, Play, Plus, Search } from "lucide-react";
import { useI18n } from "../lib/i18n";

interface TopBarProps {
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onAddClick: () => void;
  onPauseAll: () => void;
  onResumeAll: () => void;
  speedLimitBps: number;
  onChangeSpeedLimit: (bps: number) => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  searchQuery,
  onSearchChange,
  onAddClick,
  onPauseAll,
  onResumeAll,
  speedLimitBps,
  onChangeSpeedLimit,
}) => {
  const { lang, toggleLang, t } = useI18n();

  const speedPresets = [
    { label: t("topbar.speedUnlimited"), bps: 0 },
    { label: "1 MB/s", bps: 1 * 1024 * 1024 },
    { label: "2 MB/s", bps: 2 * 1024 * 1024 },
    { label: "5 MB/s", bps: 5 * 1024 * 1024 },
    { label: "10 MB/s", bps: 10 * 1024 * 1024 },
    { label: "25 MB/s", bps: 25 * 1024 * 1024 },
  ];

  return (
    <header className="h-14 shrink-0 px-5 bg-[#0B0D12] border-b border-[#232B3B] flex items-center justify-between gap-4">
      {/* Left: Search */}
      <div className="relative flex-1 max-w-md">
        <Search className="w-4 h-4 text-[#6B7280] absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
        <input
          type="text"
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder={t("topbar.searchPlaceholder")}
          className="w-full pl-9 pr-3 py-1.5 text-[13px] rounded-lg bg-[#161B26] border border-[#232B3B] focus:border-[#334155] focus:outline-none text-[#F3F4F6] placeholder:text-[#6B7280] transition-colors"
        />
      </div>

      {/* Right: Actions */}
      <div className="flex items-center gap-2">
        {/* Language Toggle (EN / TR) */}
        <button
          onClick={toggleLang}
          title={t("topbar.switchLanguageTitle")}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] hover:border-[#334155] text-[12px] font-medium text-[#9CA3AF] hover:text-[#F3F4F6] transition-colors cursor-pointer"
        >
          <Globe className="w-3.5 h-3.5 text-[#06B6D4]" />
          <span className="font-tabular tracking-wide">
            <span className={lang === "en" ? "text-[#F3F4F6] font-semibold" : "text-[#6B7280]"}>
              EN
            </span>
            <span className="mx-0.5 text-[#4B5563]">/</span>
            <span className={lang === "tr" ? "text-[#F3F4F6] font-semibold" : "text-[#6B7280]"}>
              TR
            </span>
          </span>
        </button>

        {/* Global Speed Limit Quick Dropdown */}
        <div className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161B26] border border-[#232B3B]">
          <Gauge
            className={`w-3.5 h-3.5 ${
              speedLimitBps > 0 ? "text-[#F59E0B]" : "text-[#6B7280]"
            }`}
          />
          <select
            value={speedLimitBps}
            onChange={(e) => onChangeSpeedLimit(Number(e.target.value))}
            className="bg-transparent text-[12px] font-tabular text-[#F3F4F6] focus:outline-none cursor-pointer"
            title={t("topbar.globalSpeedTitle")}
          >
            {speedPresets.map((p) => (
              <option key={p.bps} value={p.bps} className="bg-[#161B26] text-[#F3F4F6]">
                {p.label}
              </option>
            ))}
          </select>
        </div>

        <button
          onClick={onResumeAll}
          title={t("topbar.resumeAllTitle")}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] hover:border-[#334155] text-[12px] font-medium text-[#9CA3AF] hover:text-[#F3F4F6] transition-colors cursor-pointer"
        >
          <Play className="w-3.5 h-3.5 text-[#10B981]" />
          {t("topbar.resume")}
        </button>

        <button
          onClick={onPauseAll}
          title={t("topbar.pauseAllTitle")}
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#161B26] hover:bg-[#1D2433] border border-[#232B3B] hover:border-[#334155] text-[12px] font-medium text-[#9CA3AF] hover:text-[#F3F4F6] transition-colors cursor-pointer"
        >
          <Pause className="w-3.5 h-3.5 text-[#F59E0B]" />
          {t("topbar.pause")}
        </button>

        <button
          onClick={onAddClick}
          className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg accent-gradient accent-gradient-hover text-white text-[13px] font-medium shadow-md shadow-[#3B82F6]/20 transition-all cursor-pointer"
        >
          <Plus className="w-4 h-4 stroke-[2.5]" />
          {t("topbar.newDownload")}
        </button>
      </div>
    </header>
  );
};
