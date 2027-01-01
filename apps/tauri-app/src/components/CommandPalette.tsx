import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Search,
  Puzzle,
  Settings,
  Info,
  RefreshCw,
  CornerDownLeft,
  Terminal,
} from "lucide-react";
import { PluginRecord } from "../types/domain";
import { CoreNavKey, resolvePluginIcon } from "../plugins/registry";

export interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  plugins: PluginRecord[];
  onNavigateCore: (page: CoreNavKey) => void;
  onOpenPlugin: (pluginId: string) => void;
  onReloadPlugins: () => void;
}

interface PaletteItem {
  id: string;
  group: string;
  title: string;
  subtitle?: string;
  badge?: string;
  badgeTone?: "blue" | "green" | "slate";
  Icon: React.ElementType;
  keywords: string;
  run: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  open,
  onClose,
  plugins,
  onNavigateCore,
  onOpenPlugin,
  onReloadPlugins,
}) => {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIdx(0);
      setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [open]);

  const items = useMemo<PaletteItem[]>(() => {
    const pluginNavItems: PaletteItem[] = plugins
      .filter((p) => p.enabled && Boolean(p.ui?.entry))
      .map((p) => ({
        id: `pnav-${p.id}`,
        group: "已启用插件",
        title: p.navLabel || p.name,
        subtitle: p.description,
        badge: p.kind === "hybrid" ? "Rust + UI" : "UI 插件",
        badgeTone: "blue",
        Icon: resolvePluginIcon(p.icon),
        keywords: `${p.id} ${p.name} ${p.navLabel ?? ""} ${p.category} ${p.description}`,
        run: () => onOpenPlugin(p.id),
      }));

    const coreNavItems: PaletteItem[] = [
      {
        id: "nav-plugins",
        group: "宿主页面",
        title: "插件中心",
        subtitle: `管理与配置全部插件、查阅开发文档（共 ${plugins.length} 个）`,
        Icon: Puzzle,
        keywords: "plugin extension rpc 插件 扩展 文档",
        run: () => onNavigateCore("plugins"),
      },
      {
        id: "nav-settings",
        group: "宿主页面",
        title: "全局设置",
        subtitle: "应用数据目录、网络代理与缓存清理",
        Icon: Settings,
        keywords: "settings proxy mirror 缓存 设置 代理",
        run: () => onNavigateCore("settings"),
      },
      {
        id: "nav-about",
        group: "宿主页面",
        title: "关于与快捷键",
        subtitle: "版本信息、纯插件架构说明与快捷键",
        Icon: Info,
        keywords: "about shortcut 关于 快捷键",
        run: () => onNavigateCore("about"),
      },
    ];

    const rpcActionItems: PaletteItem[] = plugins
      .filter((p) => p.enabled && p.actions.length > 0)
      .flatMap((p) =>
        p.actions.map((act) => ({
          id: `plugin-act-${p.id}-${act.id}`,
          group: "插件动作",
          title: `${p.name} · ${act.name}`,
          subtitle: act.description,
          badge: act.id,
          badgeTone: "green" as const,
          Icon: Terminal,
          keywords: `${p.id} ${p.name} ${act.id} ${act.name} ${act.description}`,
          run: () => onOpenPlugin(p.id),
        }))
      );

    const quickActions: PaletteItem[] = [
      {
        id: "act-reload-plugins",
        group: "快捷操作",
        title: "重新扫描插件目录",
        subtitle: "热加载应用数据目录中新增或修改的插件",
        Icon: RefreshCw,
        keywords: "refresh reload scan 刷新 重载 插件",
        run: onReloadPlugins,
      },
    ];

    return [
      ...pluginNavItems,
      ...coreNavItems,
      ...quickActions,
      ...rpcActionItems,
    ];
  }, [plugins, onNavigateCore, onOpenPlugin, onReloadPlugins]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items.slice(0, 14);
    return items
      .filter(
        (it) =>
          it.title.toLowerCase().includes(q) ||
          (it.subtitle ?? "").toLowerCase().includes(q) ||
          it.keywords.toLowerCase().includes(q)
      )
      .slice(0, 24);
  }, [items, query]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query]);

  if (!open) return null;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIdx((i) =>
        filtered.length === 0 ? 0 : (i + 1) % filtered.length
      );
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIdx((i) =>
        filtered.length === 0
          ? 0
          : (i - 1 + filtered.length) % filtered.length
      );
    } else if (e.key === "Enter" && filtered[selectedIdx]) {
      e.preventDefault();
      filtered[selectedIdx].run();
      onClose();
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/40 backdrop-blur-[3px] flex items-start justify-center pt-[12vh] px-4 animate-fade-in"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl rounded-2xl border shadow-[0_24px_60px_rgba(15,23,42,0.22)] overflow-hidden animate-scale-in"
        style={{
          backgroundColor: "var(--dt-modal-bg, var(--dt-surface))",
          borderColor: "var(--dt-border)",
          color: "var(--dt-text)",
        }}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div
          className="flex items-center gap-3 px-4 py-3.5 border-b"
          style={{ borderColor: "var(--dt-border)" }}
        >
          <Search className="w-4 h-4 shrink-0" style={{ color: "var(--dt-primary)" }} />
          <input
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索插件、插件动作或系统页面..."
            className="flex-1 text-[14px] focus:outline-none bg-transparent"
            style={{ color: "var(--dt-text)" }}
          />
          <kbd
            className="px-1.5 py-0.5 rounded-md border font-mono text-[10.5px]"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
              color: "var(--dt-muted)",
            }}
          >
            ESC
          </kbd>
        </div>

        <div className="max-h-[50vh] overflow-y-auto p-2 space-y-0.5">
          {filtered.length === 0 ? (
            <div className="py-12 text-center text-[13px]" style={{ color: "var(--dt-muted)" }}>
              未找到匹配项，试试输入插件名称或动作关键词
            </div>
          ) : (
            filtered.map((item, idx) => {
              const active = idx === selectedIdx;
              const Icon = item.Icon;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={() => {
                    item.run();
                    onClose();
                  }}
                  className="w-full px-3 py-2.5 rounded-xl flex items-center justify-between gap-3 text-left transition-colors"
                  style={
                    active
                      ? { backgroundColor: "var(--dt-primary-soft)" }
                      : undefined
                  }
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div
                      className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0 transition-colors"
                      style={
                        active
                          ? {
                              backgroundColor: "var(--dt-primary)",
                              color: "#FFFFFF",
                            }
                          : {
                              backgroundColor: "var(--dt-surface-soft)",
                              color: "var(--dt-muted)",
                            }
                      }
                    >
                      <Icon className="w-4 h-4" />
                    </div>
                    <div className="min-w-0">
                      <div
                        className="text-[13.5px] font-semibold truncate"
                        style={{ color: "var(--dt-text)" }}
                      >
                        {item.title}
                      </div>
                      {item.subtitle && (
                        <div
                          className="text-[11.5px] truncate"
                          style={{ color: "var(--dt-muted)" }}
                        >
                          {item.subtitle}
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    {item.badge && (
                      <span
                        className={`px-2 py-0.5 rounded-md text-[11px] font-medium ${
                          item.badgeTone === "green"
                            ? "bg-[#ECFDF5] text-[#059669]"
                            : item.badgeTone === "blue"
                            ? "bg-[#EFF6FF] text-[#2563EB]"
                            : "bg-[#F1F5F9] text-[#64748B]"
                        }`}
                      >
                        {item.badge}
                      </span>
                    )}
                    <span className="text-[11px]" style={{ color: "var(--dt-subtle)" }}>
                      {item.group}
                    </span>
                    {active && (
                      <CornerDownLeft
                        className="w-3.5 h-3.5"
                        style={{ color: "var(--dt-primary)" }}
                      />
                    )}
                  </div>
                </button>
              );
            })
          )}
        </div>

        <div
          className="px-4 py-2 border-t flex items-center justify-between text-[11px]"
          style={{
            backgroundColor: "var(--dt-surface-soft)",
            borderColor: "var(--dt-border)",
            color: "var(--dt-muted)",
          }}
        >
          <span>↑↓ 选择 · Enter 打开</span>
          <span>共 {filtered.length} 项匹配</span>
        </div>
      </div>
    </div>
  );
};
