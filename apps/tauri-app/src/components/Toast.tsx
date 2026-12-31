import React, { createContext, useCallback, useContext, useState } from "react";
import { CheckCircle2, AlertCircle, AlertTriangle, Info, X } from "lucide-react";

export type ToastTone = "success" | "error" | "warning" | "info";

export interface ToastItem {
  id: string;
  tone: ToastTone;
  message: string;
  title?: string;
}

interface ToastContextValue {
  push: (tone: ToastTone, message: string, title?: string, durationMs?: number) => void;
  success: (message: string, title?: string) => void;
  error: (message: string, title?: string) => void;
  warning: (message: string, title?: string) => void;
  info: (message: string, title?: string) => void;
}

const ToastContext = createContext<ToastContextValue | null>(null);

const TONE_STYLES: Record<
  ToastTone,
  {
    container: string;
    iconColor: string;
    Icon: React.ElementType;
  }
> = {
  success: {
    container: "bg-white/95 border-[#A7F3D0] text-[#065F46]",
    iconColor: "text-[#059669]",
    Icon: CheckCircle2,
  },
  error: {
    container: "bg-white/95 border-[#FECACA] text-[#991B1B]",
    iconColor: "text-[#DC2626]",
    Icon: AlertCircle,
  },
  warning: {
    container: "bg-white/95 border-[#FDE68A] text-[#92400E]",
    iconColor: "text-[#D97706]",
    Icon: AlertTriangle,
  },
  info: {
    container: "bg-white/95 border-[#BFDBFE] text-[#1E3A8A]",
    iconColor: "text-[#1A73F8]",
    Icon: Info,
  },
};

export const ToastProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [items, setItems] = useState<ToastItem[]>([]);

  const dismiss = useCallback((id: string) => {
    setItems((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const push = useCallback(
    (tone: ToastTone, message: string, title?: string, durationMs?: number) => {
      const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      setItems((prev) => [...prev.slice(-4), { id, tone, message, title }]);
      const delay = durationMs ?? (tone === "error" ? 5000 : 3000);
      window.setTimeout(() => dismiss(id), delay);
    },
    [dismiss]
  );

  const value: ToastContextValue = {
    push,
    success: useCallback((m, t) => push("success", m, t), [push]),
    error: useCallback((m, t) => push("error", m, t), [push]),
    warning: useCallback((m, t) => push("warning", m, t), [push]),
    info: useCallback((m, t) => push("info", m, t), [push]),
  };

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div
        aria-live="polite"
        className="fixed top-12 right-4 z-[100] flex flex-col gap-2 pointer-events-none max-w-sm w-full"
      >
        {items.map((item) => {
          const style = TONE_STYLES[item.tone];
          const Icon = style.Icon;
          return (
            <div
              key={item.id}
              className={`pointer-events-auto animate-scale-in backdrop-blur-md rounded-xl border shadow-[0_10px_30px_rgba(15,23,42,0.12)] px-3.5 py-2.5 flex items-start gap-2.5 ${style.container}`}
            >
              <Icon className={`w-4 h-4 shrink-0 mt-0.5 ${style.iconColor}`} />
              <div className="flex-1 min-w-0 text-[12.5px] leading-snug">
                {item.title && <div className="font-semibold mb-0.5">{item.title}</div>}
                <div className="break-words">{item.message}</div>
              </div>
              <button
                type="button"
                onClick={() => dismiss(item.id)}
                className="p-0.5 rounded hover:bg-black/5 opacity-60 hover:opacity-100 transition-opacity shrink-0"
                aria-label="关闭提示"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          );
        })}
      </div>
    </ToastContext.Provider>
  );
};

export function useToast(): ToastContextValue {
  const ctx = useContext(ToastContext);
  if (!ctx) {
    throw new Error("useToast must be used within a ToastProvider");
  }
  return ctx;
}
