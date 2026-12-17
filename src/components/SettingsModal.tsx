import React, { useState } from "react";
import { Check, Copy, FolderOpen, Globe, Save, Shield, X } from "lucide-react";
import { api } from "../lib/api";
import { useI18n, type Language } from "../lib/i18n";
import type { AppSettings } from "../types/download";

interface SettingsModalProps {
  settings: AppSettings;
  onClose: () => void;
  onSaved: (updated: AppSettings) => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  settings,
  onClose,
  onSaved,
}) => {
  const { lang, setLang, t } = useI18n();
  const [form, setForm] = useState<AppSettings>({ ...settings });
  const [copied, setCopied] = useState(false);

  const handleBrowse = async () => {
    const picked = await api.pickFolder(form.default_download_dir);
    if (picked) setForm({ ...form, default_download_dir: picked });
  };

  const handleCopyToken = async () => {
    await navigator.clipboard.writeText(form.bridge_token);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const handleSave = async () => {
    const updated = await api.updateSettings(form);
    onSaved(updated);
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-xs flex items-center justify-center p-4 velo-modal-backdrop">
      <div className="w-full max-w-xl rounded-2xl bg-[#161B26] border border-[#232B3B] shadow-2xl overflow-hidden velo-modal-card">
        <div className="px-5 py-3.5 bg-[#11151E] border-b border-[#232B3B] flex items-center justify-between">
          <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
            {t("settings.title")}
          </h2>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-[#1D2433] text-[#6B7280] hover:text-[#F3F4F6] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4 max-h-[75vh] overflow-y-auto">
          {/* Interface Language */}
          <div>
            <label className="flex items-center gap-1.5 text-[12px] font-medium text-[#9CA3AF] mb-1.5">
              <Globe className="w-3.5 h-3.5 text-[#06B6D4]" />
              {t("settings.languageLabel")}
            </label>
            <div className="grid grid-cols-2 gap-2">
              {(
                [
                  { id: "en", label: "English (EN)" },
                  { id: "tr", label: "Türkçe (TR)" },
                ] as { id: Language; label: string }[]
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setLang(opt.id)}
                  className={`px-3 py-2 rounded-lg border text-[12.5px] font-medium transition-colors cursor-pointer ${
                    lang === opt.id
                      ? "bg-[#1D2433] border-[#3B82F6] text-[#F3F4F6]"
                      : "bg-[#0B0D12] border-[#232B3B] text-[#9CA3AF] hover:border-[#334155]"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>

          {/* Default Download Directory */}
          <div>
            <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
              {t("settings.defaultDirLabel")}
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={form.default_download_dir}
                onChange={(e) =>
                  setForm({ ...form, default_download_dir: e.target.value })
                }
                className="flex-1 px-3 py-2 rounded-lg bg-[#0B0D12] border border-[#232B3B] text-[12.5px] font-mono text-[#F3F4F6]"
              />
              <button
                onClick={handleBrowse}
                className="px-3 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[#9CA3AF] hover:text-[#F3F4F6] cursor-pointer"
              >
                <FolderOpen className="w-4 h-4" />
              </button>
            </div>
          </div>

          {/* Default Segments */}
          <div>
            <div className="flex items-center justify-between text-[12px] mb-1">
              <span className="font-medium text-[#9CA3AF]">
                {t("settings.defaultSegmentsLabel")}
              </span>
              <span className="font-tabular font-semibold text-[#06B6D4]">
                {t("settings.segmentsCount", { count: form.default_segments })}
              </span>
            </div>
            <input
              type="range"
              min={1}
              max={16}
              value={form.default_segments}
              onChange={(e) =>
                setForm({ ...form, default_segments: Number(e.target.value) })
              }
              className="w-full accent-[#3B82F6] cursor-pointer"
            />
          </div>

          {/* Default Media Quality Profile */}
          <div>
            <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1.5">
              {t("settings.defaultMediaQualityLabel")}
            </label>
            <select
              value={form.default_media_quality}
              onChange={(e) =>
                setForm({ ...form, default_media_quality: e.target.value })
              }
              className="w-full px-3 py-2 rounded-lg bg-[#0B0D12] border border-[#232B3B] text-[13px] text-[#F3F4F6]"
            >
              <option value="best" className="bg-[#161B26]">
                {t("settings.qualityBest")}
              </option>
              <option value="1080p" className="bg-[#161B26]">
                {t("media.quality.1080p")}
              </option>
              <option value="720p" className="bg-[#161B26]">
                {t("media.quality.720p")}
              </option>
              <option value="audio_mp3" className="bg-[#161B26]">
                {t("media.quality.audio_mp3")}
              </option>
            </select>
          </div>

          {/* Toggles */}
          <div className="space-y-2.5 pt-1">
            {[
              {
                key: "start_with_windows" as const,
                title: t("settings.startWithWindowsTitle"),
                desc: t("settings.startWithWindowsDesc"),
              },
              {
                key: "auto_categorize" as const,
                title: t("settings.autoCategorizeTitle"),
                desc: t("settings.autoCategorizeDesc"),
              },
              {
                key: "clipboard_watcher_enabled" as const,
                title: t("settings.clipboardTitle"),
                desc: t("settings.clipboardDesc"),
              },
              {
                key: "minimize_to_tray" as const,
                title: t("settings.minimizeToTrayTitle"),
                desc: t("settings.minimizeToTrayDesc"),
              },
            ].map((item) => (
              <div
                key={item.key}
                className="flex items-center justify-between rounded-xl bg-[#11151E] border border-[#232B3B] px-3.5 py-2.5"
              >
                <div>
                  <div className="text-[13px] font-medium text-[#F3F4F6]">
                    {item.title}
                  </div>
                  <div className="text-[11.5px] text-[#6B7280]">{item.desc}</div>
                </div>
                <input
                  type="checkbox"
                  checked={form[item.key]}
                  onChange={(e) =>
                    setForm({ ...form, [item.key]: e.target.checked })
                  }
                  className="w-4 h-4 accent-[#3B82F6] cursor-pointer"
                />
              </div>
            ))}
          </div>

          {/* Browser Extension Bridge Info */}
          <div className="rounded-xl bg-[#11151E] border border-[#232B3B] p-3.5 space-y-2">
            <div className="flex items-center gap-2 text-[12.5px] font-semibold text-[#F3F4F6]">
              <Shield className="w-4 h-4 text-[#10B981]" />
              {t("settings.bridgeTitle", { port: form.bridge_port })}
            </div>
            <p className="text-[11.5px] text-[#9CA3AF]">
              {t("settings.bridgeDesc")}
            </p>
            <div className="flex items-center gap-2">
              <code className="flex-1 px-2.5 py-1.5 rounded-lg bg-[#0B0D12] border border-[#232B3B] font-tabular text-[11.5px] text-[#06B6D4] truncate">
                {form.bridge_token}
              </code>
              <button
                onClick={handleCopyToken}
                className="px-3 py-1.5 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[12px] text-[#F3F4F6] flex items-center gap-1.5 cursor-pointer"
              >
                {copied ? (
                  <Check className="w-3.5 h-3.5 text-[#10B981]" />
                ) : (
                  <Copy className="w-3.5 h-3.5" />
                )}
                {copied ? t("settings.copied") : t("settings.copy")}
              </button>
            </div>
          </div>
        </div>

        <div className="px-5 py-3.5 bg-[#11151E] border-t border-[#232B3B] flex justify-end gap-2.5">
          <button
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg text-[13px] text-[#9CA3AF] hover:text-[#F3F4F6] hover:bg-[#1D2433] cursor-pointer"
          >
            {t("settings.cancel")}
          </button>
          <button
            onClick={handleSave}
            className="flex items-center gap-1.5 px-4 py-2 rounded-lg accent-gradient accent-gradient-hover text-white text-[13px] font-medium cursor-pointer"
          >
            <Save className="w-4 h-4" />
            {t("settings.save")}
          </button>
        </div>
      </div>
    </div>
  );
};
