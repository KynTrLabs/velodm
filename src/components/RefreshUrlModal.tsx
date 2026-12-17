import React, { useState } from "react";
import { AlertCircle, Link2, Loader2, RefreshCw, X } from "lucide-react";
import { api } from "../lib/api";
import { useI18n } from "../lib/i18n";
import type { DownloadTask } from "../types/download";

interface RefreshUrlModalProps {
  task: DownloadTask;
  onClose: () => void;
  onRefreshed: (updated: DownloadTask) => void;
}

export const RefreshUrlModal: React.FC<RefreshUrlModalProps> = ({
  task,
  onClose,
  onRefreshed,
}) => {
  const { t } = useI18n();
  const [newUrl, setNewUrl] = useState(task.url);
  const [referer, setReferer] = useState(task.headers.referer ?? "");
  const [cookie, setCookie] = useState(task.headers.cookie ?? "");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = async () => {
    const trimmed = newUrl.trim();
    if (!trimmed.startsWith("http://") && !trimmed.startsWith("https://")) {
      setError(t("refresh.urlError"));
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const updated = await api.refreshDownloadUrl(
        task.id,
        trimmed,
        {
          cookie: cookie.trim() || null,
          referer: referer.trim() || null,
          user_agent: task.headers.user_agent ?? null,
          custom: task.headers.custom,
        },
        true
      );
      onRefreshed(updated);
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
        <div className="px-5 py-3.5 bg-[#11151E] border-b border-[#232B3B] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <RefreshCw className="w-4 h-4 text-[#06B6D4]" />
            <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
              {t("refresh.title")}
            </h2>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-[#1D2433] text-[#6B7280] hover:text-[#F3F4F6] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-3.5">
          <div className="text-[12px] text-[#9CA3AF]">
            {t("refresh.descBefore")}
            <span className="text-[#F3F4F6] font-medium">{task.filename}</span>
            {t("refresh.descAfter")}
          </div>

          <div>
            <label className="block text-[12px] font-medium text-[#9CA3AF] mb-1">
              {t("refresh.newUrlLabel")}
            </label>
            <div className="relative">
              <Link2 className="w-4 h-4 text-[#6B7280] absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="url"
                value={newUrl}
                onChange={(e) => setNewUrl(e.target.value)}
                autoFocus
                className="w-full pl-9 pr-3 py-2 text-[12.5px] rounded-lg bg-[#0B0D12] border border-[#232B3B] focus:border-[#3B82F6] focus:outline-none text-[#F3F4F6]"
              />
            </div>
          </div>

          <details className="rounded-xl bg-[#11151E] border border-[#232B3B] px-3.5 py-2.5">
            <summary className="text-[12px] font-medium text-[#9CA3AF] cursor-pointer">
              {t("refresh.optionalHeaders")}
            </summary>
            <div className="mt-2.5 space-y-2">
              <input
                type="text"
                value={referer}
                onChange={(e) => setReferer(e.target.value)}
                placeholder={t("refresh.refererPlaceholder")}
                className="w-full px-3 py-1.5 text-[12px] rounded-lg bg-[#0B0D12] border border-[#232B3B] text-[#F3F4F6]"
              />
              <input
                type="text"
                value={cookie}
                onChange={(e) => setCookie(e.target.value)}
                placeholder={t("refresh.cookiePlaceholder")}
                className="w-full px-3 py-1.5 text-[12px] font-mono rounded-lg bg-[#0B0D12] border border-[#232B3B] text-[#F3F4F6]"
              />
            </div>
          </details>

          {error && (
            <div className="flex items-start gap-2 text-[12px] text-[#EF4444] bg-[#EF4444]/10 border border-[#EF4444]/30 rounded-lg px-3 py-2">
              <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
              <span>{error}</span>
            </div>
          )}
        </div>

        <div className="px-5 py-3.5 bg-[#11151E] border-t border-[#232B3B] flex justify-end gap-2.5">
          <button
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg text-[13px] text-[#9CA3AF] hover:text-[#F3F4F6] hover:bg-[#1D2433] cursor-pointer"
          >
            {t("refresh.cancel")}
          </button>
          <button
            onClick={handleSubmit}
            disabled={submitting || !newUrl.trim()}
            className="flex items-center gap-1.5 px-4 py-2 rounded-lg accent-gradient accent-gradient-hover text-white text-[13px] font-medium disabled:opacity-50 cursor-pointer"
          >
            {submitting ? (
              <Loader2 className="w-4 h-4 animate-spin" />
            ) : (
              <RefreshCw className="w-4 h-4" />
            )}
            {t("refresh.submit")}
          </button>
        </div>
      </div>
    </div>
  );
};
