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
        centerNav ? "h-12" : "h-10"
      } w-full flex items-center justify-between gap-3 px-3.5 bg-[#F2F6FC] select-none shrink-0`}
    >
      <div className="flex items-center gap-2 shrink-0">
        {onBrandClick ? (
          <button
            type="button"
            onClick={onBrandClick}
            className="flex items-center gap-2 px-1.5 py-1 rounded-lg hover:bg-white/70 transition-colors"
          >
            <AppCubeLogo className="w-5 h-5" />
            <span className="text-[13.5px] font-bold text-[#1E293B] tracking-wide">
              工具箱
            </span>
          </button>
        ) : (
          <div data-tauri-drag-region className="flex items-center gap-2 pointer-events-none">
            <AppCubeLogo className="w-5 h-5" />
            <span className="text-[13px] font-semibold text-[#1E293B] tracking-wide">
              工具箱
            </span>
          </div>
        )}
      </div>

      {centerNav && (
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 flex items-center justify-center"
        >
          {centerNav}
        </div>
      )}

      <div className="flex items-center gap-1.5 shrink-0">
        {rightActions}
        {rightActions && <span className="w-px h-4 bg-[#D8E2F0] mx-1" />}
        <div className="flex items-center gap-0.5">
          <button
            type="button"
            onClick={handleMinimize}
            aria-label="最小化"
            className="w-9 h-7 flex items-center justify-center rounded-md text-[#475569] hover:bg-[#E2EBF6] transition-colors"
          >
            <Minus className="w-3.5 h-3.5 stroke-[2]" />
          </button>
          <button
            type="button"
            onClick={handleToggleMaximize}
            aria-label="最大化"
            className="w-9 h-7 flex items-center justify-center rounded-md text-[#475569] hover:bg-[#E2EBF6] transition-colors"
          >
            <Square className="w-3 h-3 stroke-[2]" />
          </button>
          <button
            type="button"
            onClick={handleClose}
            aria-label="关闭"
            className="w-9 h-7 flex items-center justify-center rounded-md text-[#475569] hover:bg-[#EF4444] hover:text-white transition-colors"
          >
            <X className="w-4 h-4 stroke-[2]" />
          </button>
        </div>
      </div>
    </header>
  );
};
