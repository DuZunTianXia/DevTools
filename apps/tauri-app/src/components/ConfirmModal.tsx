import React, { useEffect } from "react";
import { AlertTriangle, Trash2, X } from "lucide-react";

export interface ConfirmModalProps {
  open: boolean;
  title: string;
  description: string;
  detail?: string;
  confirmText?: string;
  cancelText?: string;
  danger?: boolean;
  busy?: boolean;
  onConfirm: () => void | Promise<void>;
  onCancel: () => void;
}

export const ConfirmModal: React.FC<ConfirmModalProps> = ({
  open,
  title,
  description,
  detail,
  confirmText = "确认删除",
  cancelText = "取消",
  danger = true,
  busy = false,
  onConfirm,
  onCancel,
}) => {
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) {
        onCancel();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, busy, onCancel]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-[80] bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget && !busy) onCancel();
      }}
    >
      <div
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="confirm-modal-title"
        className="w-full max-w-md bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.24)] overflow-hidden"
      >
        <div
          className={`px-5 py-4 border-b flex items-center justify-between gap-3 ${
            danger
              ? "border-[#FEE2E2] bg-gradient-to-r from-[#FEF2F2] via-white to-white"
              : "border-[#E5ECF6] bg-gradient-to-r from-[#EFF6FF] via-white to-white"
          }`}
        >
          <div className="flex items-center gap-3 min-w-0">
            <div
              className={`w-9 h-9 rounded-xl flex items-center justify-center shrink-0 ${
                danger
                  ? "bg-[#FEE2E2] text-[#DC2626]"
                  : "bg-[#DBEAFE] text-[#2563EB]"
              }`}
            >
              {danger ? (
                <Trash2 className="w-[18px] h-[18px]" />
              ) : (
                <AlertTriangle className="w-[18px] h-[18px]" />
              )}
            </div>
            <h3
              id="confirm-modal-title"
              className="text-[15px] font-bold text-[#0F172A] truncate"
            >
              {title}
            </h3>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={onCancel}
            aria-label="关闭确认弹窗"
            className="w-7 h-7 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center transition-colors disabled:opacity-50"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="px-5 py-4 space-y-3 bg-white">
          <p className="text-[13px] text-[#334155] leading-relaxed">
            {description}
          </p>
          {detail && (
            <div className="px-3 py-2 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] font-mono text-[11.5px] text-[#475569] break-all">
              {detail}
            </div>
          )}
        </div>

        <div className="px-5 py-3.5 border-t border-[#E5ECF6] bg-[#F8FAFD] flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={onCancel}
            className="h-8 px-4 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[12.5px] font-medium text-[#475569] transition-colors disabled:opacity-50"
          >
            {cancelText}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => void onConfirm()}
            className={`h-8 px-4 rounded-lg text-white text-[12.5px] font-semibold inline-flex items-center gap-1.5 shadow-sm transition-colors disabled:opacity-50 ${
              danger
                ? "bg-[#DC2626] hover:bg-[#B91C1C]"
                : "bg-[#2563EB] hover:bg-[#1D4ED8]"
            }`}
          >
            <span>{busy ? "处理中..." : confirmText}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
