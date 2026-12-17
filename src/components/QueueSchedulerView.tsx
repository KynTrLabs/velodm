import React, { useEffect, useState } from "react";
import { Check, Clock, Layers, Power, Save } from "lucide-react";
import { api } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type { PostCompletionAction, QueueConfig } from "../types/download";

export const QueueSchedulerView: React.FC = () => {
  const { t } = useI18n();
  const [config, setConfig] = useState<QueueConfig>({
    max_concurrent: 3,
    schedule_enabled: false,
    start_time: "02:00",
    stop_time: "07:00",
    post_action: "none",
  });
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api.getQueueConfig().then(setConfig).catch(() => {});
  }, []);

  const handleSave = async () => {
    const updated = await api.updateQueueConfig(config);
    setConfig(updated);
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-5 max-w-3xl">
      <div>
        <h1 className="text-[18px] font-semibold text-[#F3F4F6] flex items-center gap-2">
          <Clock className="w-5 h-5 text-[#06B6D4]" />
          {t("scheduler.title")}
        </h1>
        <p className="text-[13px] text-[#9CA3AF] mt-1">
          {t("scheduler.subtitle")}
        </p>
      </div>

      {/* Concurrency Card */}
      <div className="rounded-2xl bg-[#161B26] border border-[#232B3B] p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <Layers className="w-4 h-4 text-[#3B82F6]" />
            <div>
              <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
                {t("scheduler.maxConcurrent")}
              </h2>
              <p className="text-[12px] text-[#9CA3AF]">
                {t("scheduler.maxConcurrentDesc")}
              </p>
            </div>
          </div>
          <span className="font-tabular text-[16px] font-semibold text-[#06B6D4]">
            {config.max_concurrent}
          </span>
        </div>
        <input
          type="range"
          min={1}
          max={10}
          value={config.max_concurrent}
          onChange={(e) =>
            setConfig({ ...config, max_concurrent: Number(e.target.value) })
          }
          className="w-full accent-[#3B82F6] cursor-pointer"
        />
      </div>

      {/* Time Window Scheduler */}
      <div className="rounded-2xl bg-[#161B26] border border-[#232B3B] p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
              {t("scheduler.timeWindow")}
            </h2>
            <p className="text-[12px] text-[#9CA3AF]">
              {t("scheduler.timeWindowDesc")}
            </p>
          </div>
          <label className="relative inline-flex items-center cursor-pointer">
            <input
              type="checkbox"
              checked={config.schedule_enabled}
              onChange={(e) =>
                setConfig({ ...config, schedule_enabled: e.target.checked })
              }
              className="sr-only peer"
            />
            <div className="w-10 h-5 bg-[#232B3B] rounded-full peer peer-checked:bg-[#3B82F6] after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5" />
          </label>
        </div>

        <div className="grid grid-cols-2 gap-4">
          <div>
            <label className="block text-[12px] text-[#9CA3AF] mb-1.5">
              {t("scheduler.startTime")}
            </label>
            <input
              type="time"
              value={config.start_time}
              onChange={(e) =>
                setConfig({ ...config, start_time: e.target.value })
              }
              className="w-full px-3 py-2 rounded-lg bg-[#0B0D12] border border-[#232B3B] font-tabular text-[13px] text-[#F3F4F6]"
            />
          </div>
          <div>
            <label className="block text-[12px] text-[#9CA3AF] mb-1.5">
              {t("scheduler.stopTime")}
            </label>
            <input
              type="time"
              value={config.stop_time}
              onChange={(e) =>
                setConfig({ ...config, stop_time: e.target.value })
              }
              className="w-full px-3 py-2 rounded-lg bg-[#0B0D12] border border-[#232B3B] font-tabular text-[13px] text-[#F3F4F6]"
            />
          </div>
        </div>
      </div>

      {/* Post-Completion Action */}
      <div className="rounded-2xl bg-[#161B26] border border-[#232B3B] p-5 space-y-3">
        <div className="flex items-center gap-2">
          <Power className="w-4 h-4 text-[#F59E0B]" />
          <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
            {t("scheduler.postAction")}
          </h2>
        </div>
        <div className="grid grid-cols-3 gap-2.5">
          {(
            [
              { id: "none", label: t("scheduler.actionNone") },
              { id: "sleep", label: t("scheduler.actionSleep") },
              { id: "shutdown", label: t("scheduler.actionShutdown") },
            ] as { id: PostCompletionAction; label: string }[]
          ).map((opt) => (
            <button
              key={opt.id}
              onClick={() => setConfig({ ...config, post_action: opt.id })}
              className={`px-3 py-2.5 rounded-xl border text-[12.5px] font-medium transition-colors cursor-pointer ${
                config.post_action === opt.id
                  ? "bg-[#1D2433] border-[#3B82F6] text-[#F3F4F6]"
                  : "bg-[#11151E] border-[#232B3B] text-[#9CA3AF] hover:border-[#334155]"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className="flex justify-end">
        <button
          onClick={handleSave}
          className="flex items-center gap-2 px-5 py-2.5 rounded-xl accent-gradient accent-gradient-hover text-white text-[13px] font-medium shadow-md shadow-[#3B82F6]/25 cursor-pointer"
        >
          {saved ? <Check className="w-4 h-4" /> : <Save className="w-4 h-4" />}
          {saved ? t("scheduler.saved") : t("scheduler.save")}
        </button>
      </div>
    </div>
  );
};
