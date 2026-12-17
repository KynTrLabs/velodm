import React from "react";
import { AlertTriangle, Trash2, X } from "lucide-react";
import { useI18n } from "../lib/i18n";
import type { DownloadTask } from "../types/download";

interface DeleteConfirmModalProps {
  task: DownloadTask;
  onClose: () => void;
  onConfirm: (deleteFile: boolean) => void;
}

export const DeleteConfirmModal: React.FC<DeleteConfirmModalProps> = ({
  task,
  onClose,
  onConfirm,
}) => {
  const { t } = useI18n();

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-xs flex items-center justify-center p-4 velo-modal-backdrop">
      <div className="w-full max-w-md rounded-2xl bg-[#161B26] border border-[#232B3B] shadow-2xl overflow-hidden velo-modal-card">
        <div className="px-5 py-3.5 bg-[#11151E] border-b border-[#232B3B] flex items-center justify-between">
          <div className="flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 text-[#F59E0B]" />
            <h2 className="text-[14px] font-semibold text-[#F3F4F6]">
              {t("delete.title")}
            </h2>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-[#1D2433] text-[#6B7280] hover:text-[#F3F4F6] cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-2">
          <p className="text-[13px] text-[#F3F4F6] font-medium break-all">
            {task.filename}
          </p>
          <p className="text-[12px] text-[#9CA3AF]">
            {t("delete.desc")}
          </p>
        </div>

        <div className="px-5 py-3.5 bg-[#11151E] border-t border-[#232B3B] flex flex-wrap items-center justify-end gap-2">
          <button
            onClick={onClose}
            className="px-3 py-2 rounded-lg text-[12.5px] text-[#9CA3AF] hover:text-[#F3F4F6] hover:bg-[#1D2433] cursor-pointer"
          >
            {t("delete.cancel")}
          </button>
          <button
            onClick={() => onConfirm(false)}
            className="px-3.5 py-2 rounded-lg bg-[#1D2433] hover:bg-[#232B3B] border border-[#334155] text-[12.5px] font-medium text-[#F3F4F6] cursor-pointer"
          >
            {t("delete.listOnly")}
          </button>
          <button
            onClick={() => onConfirm(true)}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-[#EF4444] hover:bg-[#DC2626] text-white text-[12.5px] font-medium cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            {t("delete.fromDisk")}
          </button>
        </div>
      </div>
    </div>
  );
};
