import React from "react";
import { Minus, Square, X } from "lucide-react";
import { AppCubeLogo } from "./BrandIcons";

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

interface TitleBarProps {
  onBrandClick?: () => void;
  centerNav?: React.ReactNode;
  rightActions?: React.ReactNode;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  onBrandClick,
  centerNav,
  rightActions,
}) => {
  const handleMinimize = async () => {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  };

  const handleToggleMaximize = async () => {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().toggleMaximize();
  };

  const handleClose = async () => {
    if (!isTauri()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  };

  return (
    <header
      data-tauri-drag-region
      className={`${
        centerNav ? "h-[50px]" : "h-10"
      } w-full flex items-center justify-between gap-3 px-3.5 select-none shrink-0`}
      style={{
        backgroundColor: "var(--dt-titlebar-bg, var(--dt-bg))",
        color: "var(--dt-text)",
      }}
    >
      <div className="flex items-center gap-2 shrink-0 whitespace-nowrap">
        {onBrandClick ? (
          <button
            type="button"
            onClick={onBrandClick}
            className="flex items-center gap-2 px-2 py-1 rounded-xl hover:opacity-85 transition-opacity whitespace-nowrap shrink-0"
          >
            <AppCubeLogo className="w-5 h-5 shrink-0" />
            <span
              className="text-[13.5px] font-bold tracking-wide whitespace-nowrap"
              style={{ color: "var(--dt-text)" }}
            >
              工具箱
            </span>
          </button>
        ) : (
          <div data-tauri-drag-region className="flex items-center gap-2 pointer-events-none whitespace-nowrap">
            <AppCubeLogo className="w-5 h-5 shrink-0" />
            <span
              className="text-[13px] font-semibold tracking-wide whitespace-nowrap"
              style={{ color: "var(--dt-text)" }}
            >
              工具箱
            </span>
          </div>
        )}
      </div>

      {centerNav && (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 flex items-center justify-center px-1 overflow-hidden"
        >
          {centerNav}
        </div>
      )}

      <div className="flex items-center gap-1.5 shrink-0 whitespace-nowrap">
        {rightActions}
        {rightActions && (
          <span
            className="w-px h-4 mx-1 shrink-0"
            style={{ backgroundColor: "var(--dt-border-strong)" }}
          />
        )}
        <div className="flex items-center gap-0.5 shrink-0">
          <button
            type="button"
            onClick={handleMinimize}
            aria-label="最小化"
            className="w-8 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 transition-colors"
            style={{ color: "var(--dt-muted)" }}
          >
            <Minus className="w-3.5 h-3.5 stroke-[2]" />
          </button>
          <button
            type="button"
            onClick={handleToggleMaximize}
            aria-label="最大化"
            className="w-8 h-7 flex items-center justify-center rounded-lg hover:bg-black/5 transition-colors"
            style={{ color: "var(--dt-muted)" }}
          >
            <Square className="w-3 h-3 stroke-[2]" />
          </button>
          <button
            type="button"
            onClick={handleClose}
            aria-label="关闭"
            className="w-8 h-7 flex items-center justify-center rounded-lg hover:bg-[#EF4444] hover:text-white transition-colors"
            style={{ color: "var(--dt-muted)" }}
          >
            <X className="w-4 h-4 stroke-[2]" />
          </button>
        </div>
      </div>
    </header>
  );
};
