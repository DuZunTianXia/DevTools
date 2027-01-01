import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  PanelLeft,
  PanelLeftClose,
  PanelTop,
  LayoutPanelLeft,
  Search,
  Puzzle,
} from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { CommandPalette } from "./components/CommandPalette";
import { PluginContainerView } from "./components/PluginContainerView";
import { AppCubeLogo } from "./components/BrandIcons";
import { PluginsView } from "./views/PluginsView";
import { AboutView, SettingsView } from "./views/SettingsAboutView";
import { PluginRecord } from "./types/domain";
import { apiBridge } from "./services/bridge";
import { useToast } from "./components/Toast";
import {
  buildPrimaryNav,
  CoreNavKey,
  getStatusHintForRoute,
  NavItemDef,
  SECONDARY_NAV,
} from "./plugins/registry";

type AppRoute =
  | { page: "plugin_ui"; pluginId: string }
  | { page: "plugins" }
  | { page: "settings" }
  | { page: "about" };

type MenuLayout = "side" | "top";

export default function App() {
  const toast = useToast();
  const [route, setRoute] = useState<AppRoute>({ page: "plugins" });
  const [dragPluginId, setDragPluginId] = useState<string | null>(null);
  const [dragOverPluginId, setDragOverPluginId] = useState<string | null>(null);
  const [initialRouteResolved, setInitialRouteResolved] = useState(false);
  const [menuLayout, setMenuLayout] = useState<MenuLayout>(() => {
    const saved = localStorage.getItem("devtools_menu_layout");
    return saved === "side" ? "side" : "top";
  });
  const [sidebarCollapsed, setSidebarCollapsed] = useState<boolean>(() => {
    const saved = localStorage.getItem("devtools_sidebar_collapsed");
    return saved === null ? true : saved === "true";
  });

  const [plugins, setPlugins] = useState<PluginRecord[]>([]);
  const [loadingPlugins, setLoadingPlugins] = useState(false);
  const [reloadGeneration, setReloadGeneration] = useState(0);
  const [initialRpcPluginId, setInitialRpcPluginId] = useState<string | null>(
    null
  );
  const [pluginLaunchParams, setPluginLaunchParams] = useState<
    Record<string, Record<string, unknown>>
  >({});
  const [paletteOpen, setPaletteOpen] = useState(false);

  const primaryNav = useMemo(() => buildPrimaryNav(plugins), [plugins]);

  const toggleMenuLayout = () => {
    setMenuLayout((prev) => {
      const next: MenuLayout = prev === "side" ? "top" : "side";
      localStorage.setItem("devtools_menu_layout", next);
      return next;
    });
  };

  const toggleSidebarCollapsed = () => {
    setSidebarCollapsed((prev) => {
      const next = !prev;
      localStorage.setItem("devtools_sidebar_collapsed", String(next));
      return next;
    });
  };

  const loadPlugins = useCallback(async () => {
    setLoadingPlugins(true);
    try {
      const list = await apiBridge.listPlugins();
      setPlugins(list);
      setInitialRouteResolved((resolved) => {
        if (!resolved) {
          const firstUi = list.find((p) => p.enabled && p.ui?.entry);
          if (firstUi) {
            setRoute({ page: "plugin_ui", pluginId: firstUi.id });
          } else {
            setRoute({ page: "plugins" });
          }
        }
        return true;
      });
    } catch {
      setPlugins([]);
      setInitialRouteResolved(true);
    } finally {
      setLoadingPlugins(false);
    }
  }, []);

  useEffect(() => {
    void loadPlugins();
  }, [loadPlugins]);

  // Apply persisted & plugin-driven CSS theme tokens safely (never grants raw DOM/Token access)
  useEffect(() => {
    const THEME_KEYS = [
      "bg",
      "surface",
      "surface-soft",
      "border",
      "border-strong",
      "primary",
      "primary-hover",
      "primary-soft",
      "text",
      "muted",
      "subtle",
      "titlebar-bg",
      "modal-bg",
      "radius",
    ];
    const applyTokens = (tokens: Record<string, string>) => {
      const root = document.documentElement;
      for (const k of THEME_KEYS) {
        if (tokens[k]) {
          root.style.setProperty(`--dt-${k}`, tokens[k]);
        } else {
          root.style.removeProperty(`--dt-${k}`);
        }
      }
    };
    try {
      const saved = localStorage.getItem("devtools_host_theme");
      if (saved) applyTokens(JSON.parse(saved));
    } catch {
      // ignore corrupted theme json
    }
    const onTheme = (ev: Event) => {
      const detail = (ev as CustomEvent<{ tokens: Record<string, string> }>).detail;
      applyTokens(detail?.tokens || {});
    };
    window.addEventListener("devtools:host-theme-changed", onTheme);
    return () => window.removeEventListener("devtools:host-theme-changed", onTheme);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.key === ",") {
        e.preventDefault();
        setRoute({ page: "settings" });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const activePlugin = useMemo(() => {
    if (route.page !== "plugin_ui") return undefined;
    return plugins.find((p) => p.id === route.pluginId);
  }, [plugins, route]);

  useEffect(() => {
    if (
      initialRouteResolved &&
      route.page === "plugin_ui" &&
      (!activePlugin || !activePlugin.enabled)
    ) {
      setRoute({ page: "plugins" });
    }
  }, [initialRouteResolved, route, activePlugin]);

  const openPluginById = useCallback(
    (pluginId: string, params?: Record<string, unknown>) => {
      const target = plugins.find((p) => p.id === pluginId);
      if (!target || !target.enabled) {
        setRoute({ page: "plugins" });
        return;
      }
      if (params) {
        setPluginLaunchParams((prev) => ({
          ...prev,
          [pluginId]: { ...params, _ts: Date.now() },
        }));
      }
      if (target.ui?.entry) {
        setRoute({ page: "plugin_ui", pluginId });
      } else {
        setInitialRpcPluginId(pluginId);
        setRoute({ page: "plugins" });
      }
    },
    [plugins]
  );

  const navigateItem = (item: NavItemDef) => {
    if (item.target.kind === "core") {
      setRoute({ page: item.target.page });
      if (item.target.page === "plugins") {
        void loadPlugins();
      }
    } else {
      openPluginById(item.target.pluginId);
    }
  };

  const isNavItemActive = (item: NavItemDef): boolean => {
    if (item.target.kind === "plugin_ui") {
      return (
        route.page === "plugin_ui" && route.pluginId === item.target.pluginId
      );
    }
    return route.page === item.target.page;
  };

  const reloadPlugins = useCallback(async () => {
    setLoadingPlugins(true);
    try {
      const list = await apiBridge.reloadPlugins();
      setPlugins(list);
      setReloadGeneration((g) => g + 1);
      window.dispatchEvent(
        new CustomEvent("devtools:plugins-reloaded", {
          detail: { count: list.length },
        })
      );
      toast.success(`热重载完成：已刷新 ${list.length} 个插件并重启后端进程`);
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setLoadingPlugins(false);
    }
  }, [toast]);

  const handleTogglePlugin = async (pluginId: string, enabled: boolean) => {
    const updated = await apiBridge.setPluginEnabled(pluginId, enabled);
    setPlugins(updated);
    setReloadGeneration((g) => g + 1);
  };

  const handleReorderDrop = async (fromId: string, toId: string) => {
    setDragPluginId(null);
    setDragOverPluginId(null);
    if (!fromId || !toId || fromId === toId) return;
    const ids = plugins.map((p) => p.id);
    const fromIdx = ids.indexOf(fromId);
    const toIdx = ids.indexOf(toId);
    if (fromIdx < 0 || toIdx < 0) return;
    const nextIds = [...ids];
    const [moved] = nextIds.splice(fromIdx, 1);
    nextIds.splice(toIdx, 0, moved);
    // Optimistically reorder immediately
    setPlugins((prev) => {
      const byId = new Map(prev.map((p) => [p.id, p]));
      return nextIds.map((id) => byId.get(id)!).filter(Boolean);
    });
    try {
      const saved = await apiBridge.reorderPlugins(nextIds);
      setPlugins(saved);
      toast.success("已保存插件显示顺序");
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
      void loadPlugins();
    }
  };

  const handleCreateSamplePlugin = async (
    template: "rust-native" | "python-toolbox" | "node-toolbox" | "hybrid-ui"
  ) => {
    const updated = await apiBridge.createSamplePlugin(template);
    setPlugins(updated);
  };

  const handleUninstallPlugin = async (pluginId: string) => {
    const updated = await apiBridge.uninstallPlugin(pluginId);
    setPlugins(updated);
  };

  const handleOpenPluginsDir = async () => {
    await apiBridge.openPluginsDir();
  };

  const openFirstPluginOrCenter = () => {
    const firstUi = plugins.find((p) => p.enabled && p.ui?.entry);
    if (firstUi) {
      setRoute({ page: "plugin_ui", pluginId: firstUi.id });
    } else {
      setRoute({ page: "plugins" });
    }
  };

  const enabledPluginCount = plugins.filter((p) => p.enabled).length;
  const isEdgeToEdge = route.page === "plugin_ui";

  // Dedicated floating / standalone plugin window mode (`?pluginWindow=<pluginId>`)
  const standalonePluginId = useMemo(() => {
    try {
      return new URLSearchParams(window.location.search).get("pluginWindow");
    } catch {
      return null;
    }
  }, []);

  if (standalonePluginId) {
    const target = plugins.find((p) => p.id === standalonePluginId);
    return (
      <div
        className="h-screen w-screen overflow-hidden"
        style={{ backgroundColor: "var(--dt-surface)", color: "var(--dt-text)" }}
      >
        {target ? (
          <PluginContainerView
            plugin={target}
            reloadVersion={reloadGeneration}
            launchParams={pluginLaunchParams[target.id] ?? null}
            onOpenPlugin={openPluginById}
          />
        ) : (
          <div className="h-full flex items-center justify-center text-[13px] opacity-70">
            正在加载插件独立窗口...
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      className="h-screen w-screen flex flex-col overflow-hidden select-none"
      style={{ backgroundColor: "var(--dt-bg)", color: "var(--dt-text)" }}
    >
      <TitleBar
        onBrandClick={
          menuLayout === "top" ? openFirstPluginOrCenter : undefined
        }
        centerNav={
          menuLayout === "top" ? (
            <nav
              onWheel={(e) => {
                if (e.deltaY !== 0) {
                  e.currentTarget.scrollLeft += e.deltaY;
                }
              }}
              className="max-w-full flex items-center gap-1 p-1 rounded-xl border shadow-[0_2px_8px_rgba(15,23,42,0.05)] overflow-x-auto no-scrollbar backdrop-blur-md"
              style={{
                backgroundColor: "var(--dt-surface)",
                borderColor: "var(--dt-border)",
              }}
            >
              {primaryNav.map((item) => {
                const active = isNavItemActive(item);
                const Icon = item.Icon;
                const pluginId =
                  item.target.kind === "plugin_ui" ? item.target.pluginId : null;
                const isDragOver = pluginId !== null && dragOverPluginId === pluginId;
                return (
                  <button
                    key={item.id}
                    type="button"
                    draggable={pluginId !== null}
                    title={pluginId ? `${item.label}（可拖拽调整顺序）` : item.label}
                    onDragStart={() => {
                      if (pluginId) setDragPluginId(pluginId);
                    }}
                    onDragOver={(e) => {
                      if (pluginId && dragPluginId && dragPluginId !== pluginId) {
                        e.preventDefault();
                        setDragOverPluginId(pluginId);
                      }
                    }}
                    onDragLeave={() => {
                      if (dragOverPluginId === pluginId) setDragOverPluginId(null);
                    }}
                    onDrop={(e) => {
                      if (pluginId && dragPluginId) {
                        e.preventDefault();
                        void handleReorderDrop(dragPluginId, pluginId);
                      }
                    }}
                    onDragEnd={() => {
                      setDragPluginId(null);
                      setDragOverPluginId(null);
                    }}
                    onClick={() => navigateItem(item)}
                    className={`h-7 px-2.5 rounded-lg text-[12px] inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 transition-all ${
                      active ? "font-semibold shadow-[0_1px_3px_rgba(37,99,235,0.12)]" : "font-medium hover:opacity-90"
                    } ${pluginId ? "cursor-pointer active:cursor-grabbing" : ""} ${
                      isDragOver ? "ring-2 ring-[#2563EB]" : ""
                    } ${dragPluginId === pluginId ? "opacity-50" : ""}`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-primary-soft)",
                            color: "var(--dt-primary)",
                          }
                        : {
                            backgroundColor: "transparent",
                            color: "var(--dt-muted)",
                          }
                    }
                  >
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span className="whitespace-nowrap">{item.label}</span>
                    {item.badgeCount !== undefined && (
                      <span className="px-1.5 py-[1px] rounded-full bg-[#ECFDF5] text-[#059669] text-[10px] font-semibold tabular-nums shrink-0 leading-none">
                        +{item.badgeCount}
                      </span>
                    )}
                  </button>
                );
              })}
            </nav>
          ) : undefined
        }
        rightActions={
          menuLayout === "top" ? (
            <div className="flex items-center gap-1 whitespace-nowrap shrink-0">
              <button
                type="button"
                onClick={() => setPaletteOpen(true)}
                title="全局命令面板 (Ctrl+K)"
                className="h-7 px-2.5 rounded-lg border text-[12px] inline-flex items-center gap-1.5 mr-0.5 whitespace-nowrap shrink-0 transition-colors hover:opacity-90 shadow-[0_1px_2px_rgba(15,23,42,0.03)]"
                style={{
                  backgroundColor: "var(--dt-surface)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-muted)",
                }}
              >
                <Search className="w-3.5 h-3.5 shrink-0" />
                <span className="hidden xl:inline whitespace-nowrap">快捷搜索</span>
                <kbd
                  className="px-1 rounded font-mono text-[10px] shrink-0"
                  style={{
                    backgroundColor: "var(--dt-surface-soft)",
                    color: "var(--dt-muted)",
                  }}
                >
                  Ctrl+K
                </kbd>
              </button>
              {SECONDARY_NAV.map((item) => {
                const active = isNavItemActive(item);
                const Icon = item.Icon;
                return (
                  <button
                    key={item.id}
                    type="button"
                    title={item.label}
                    onClick={() => navigateItem(item)}
                    className={`h-7 px-2.5 rounded-lg text-[12px] inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 transition-colors ${
                      active ? "font-semibold" : "font-medium hover:opacity-90"
                    }`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-primary-soft)",
                            color: "var(--dt-primary)",
                          }
                        : {
                            backgroundColor: "transparent",
                            color: "var(--dt-muted)",
                          }
                    }
                  >
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span className="hidden xl:inline whitespace-nowrap">{item.label}</span>
                  </button>
                );
              })}
            </div>
          ) : undefined
        }
      />

      <div className="flex-1 min-h-0 flex px-2.5 gap-2.5">
        {menuLayout === "side" && (
          <aside
            className={`shrink-0 flex flex-col justify-between rounded-2xl border shadow-[0_2px_12px_rgba(15,23,42,0.04)] py-3 transition-[width] duration-200 ${
              sidebarCollapsed ? "w-[62px] items-center px-1.5" : "w-[200px] px-2.5"
            }`}
            style={{
              backgroundColor: "var(--dt-surface)",
              borderColor: "var(--dt-border)",
            }}
          >
            <div className="w-full flex flex-col gap-1 overflow-y-auto no-scrollbar">
              <button
                type="button"
                onClick={openFirstPluginOrCenter}
                title="工具箱"
                className={`mb-2.5 flex items-center rounded-xl transition-opacity hover:opacity-85 ${
                  sidebarCollapsed
                    ? "justify-center w-11 h-11 mx-auto"
                    : "gap-2.5 px-2.5 py-2"
                }`}
              >
                <AppCubeLogo size={sidebarCollapsed ? 28 : 26} />
                {!sidebarCollapsed && (
                  <span
                    className="text-[14px] font-bold truncate"
                    style={{ color: "var(--dt-text)" }}
                  >
                    工具箱
                  </span>
                )}
              </button>

              {primaryNav.map((item) => {
                const active = isNavItemActive(item);
                const Icon = item.Icon;
                const pluginId =
                  item.target.kind === "plugin_ui" ? item.target.pluginId : null;
                const isDragOver = pluginId !== null && dragOverPluginId === pluginId;
                return (
                  <button
                    key={item.id}
                    type="button"
                    draggable={pluginId !== null}
                    onDragStart={() => {
                      if (pluginId) setDragPluginId(pluginId);
                    }}
                    onDragOver={(e) => {
                      if (pluginId && dragPluginId && dragPluginId !== pluginId) {
                        e.preventDefault();
                        setDragOverPluginId(pluginId);
                      }
                    }}
                    onDragLeave={() => {
                      if (dragOverPluginId === pluginId) setDragOverPluginId(null);
                    }}
                    onDrop={(e) => {
                      if (pluginId && dragPluginId) {
                        e.preventDefault();
                        void handleReorderDrop(dragPluginId, pluginId);
                      }
                    }}
                    onDragEnd={() => {
                      setDragPluginId(null);
                      setDragOverPluginId(null);
                    }}
                    onClick={() => navigateItem(item)}
                    title={
                      sidebarCollapsed
                        ? item.label
                        : pluginId
                        ? `${item.label}（可拖拽调整顺序）`
                        : undefined
                    }
                    className={`group relative flex items-center rounded-xl transition-all ${
                      sidebarCollapsed
                        ? "justify-center w-11 h-10 mx-auto"
                        : "gap-2.5 px-3 h-10 w-full"
                    } ${active ? "font-semibold" : "font-medium hover:opacity-90"} ${
                      isDragOver ? "ring-2 ring-[#2563EB]" : ""
                    } ${dragPluginId === pluginId ? "opacity-50" : ""}`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-primary-soft)",
                            color: "var(--dt-primary)",
                          }
                        : { color: "var(--dt-muted)" }
                    }
                  >
                    {active && (
                      <span
                        className="absolute left-0 top-2 bottom-2 w-[3px] rounded-r-full"
                        style={{ backgroundColor: "var(--dt-primary)" }}
                      />
                    )}
                    <Icon className="w-[18px] h-[18px] shrink-0" />
                    {!sidebarCollapsed && (
                      <span className="text-[13px] truncate flex-1 text-left">
                        {item.label}
                      </span>
                    )}
                    {!sidebarCollapsed && item.badgeCount !== undefined && (
                      <span className="px-1.5 py-[1px] rounded-full bg-[#ECFDF5] text-[#059669] text-[10.5px] font-semibold tabular-nums">
                        +{item.badgeCount}
                      </span>
                    )}
                    {sidebarCollapsed && (
                      <span className="pointer-events-none opacity-0 group-hover:opacity-100 transition-opacity absolute left-[56px] z-50 px-2.5 py-1 rounded-lg bg-[#0F172A] text-white text-[12px] font-medium whitespace-nowrap shadow-lg">
                        {item.label}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>

            <div
              className="w-full flex flex-col gap-1 pt-2 border-t"
              style={{ borderColor: "var(--dt-border)" }}
            >
              {SECONDARY_NAV.map((item) => {
                const active = isNavItemActive(item);
                const Icon = item.Icon;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => navigateItem(item)}
                    title={sidebarCollapsed ? item.label : undefined}
                    className={`group relative flex items-center rounded-xl transition-all ${
                      sidebarCollapsed
                        ? "justify-center w-11 h-9 mx-auto"
                        : "gap-2.5 px-3 h-9 w-full"
                    } ${active ? "font-semibold" : "font-medium hover:opacity-90"}`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-primary-soft)",
                            color: "var(--dt-primary)",
                          }
                        : { color: "var(--dt-muted)" }
                    }
                  >
                    <Icon className="w-[17px] h-[17px] shrink-0" />
                    {!sidebarCollapsed && (
                      <span className="text-[13px] truncate">{item.label}</span>
                    )}
                    {sidebarCollapsed && (
                      <span className="pointer-events-none opacity-0 group-hover:opacity-100 transition-opacity absolute left-[56px] z-50 px-2.5 py-1 rounded-lg bg-[#0F172A] text-white text-[12px] font-medium whitespace-nowrap shadow-lg">
                        {item.label}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </aside>
        )}

        <main
          className={`flex-1 min-w-0 rounded-2xl border shadow-[0_2px_14px_rgba(15,23,42,0.04)] overflow-hidden flex flex-col ${
            isEdgeToEdge ? "" : "px-6 py-5"
          }`}
          style={{
            backgroundColor: "var(--dt-surface)",
            borderColor: "var(--dt-border)",
          }}
        >
          <div className="flex-1 min-h-0 overflow-hidden">
            {route.page === "plugin_ui" && activePlugin && (
              <PluginContainerView
                plugin={activePlugin}
                reloadVersion={reloadGeneration}
                launchParams={pluginLaunchParams[activePlugin.id] ?? null}
                onOpenPlugin={openPluginById}
              />
            )}

            {route.page === "plugins" && (
              <PluginsView
                plugins={plugins}
                loading={loadingPlugins}
                initialPluginId={initialRpcPluginId}
                onConsumeInitialPlugin={() => setInitialRpcPluginId(null)}
                onReload={reloadPlugins}
                onTogglePlugin={handleTogglePlugin}
                onCreateSamplePlugin={handleCreateSamplePlugin}
                onUninstallPlugin={handleUninstallPlugin}
                onOpenPluginsDir={handleOpenPluginsDir}
                onOpenUiPlugin={(pluginId) => openPluginById(pluginId)}
              />
            )}

            {route.page === "settings" && <SettingsView />}

            {route.page === "about" && <AboutView />}
          </div>
        </main>
      </div>

      <footer
        className="h-7 px-3.5 flex items-center justify-between gap-3 text-[11.5px] shrink-0"
        style={{ color: "var(--dt-muted)" }}
      >
        <div className="flex items-center gap-1.5">
          {menuLayout === "side" && (
            <button
              type="button"
              onClick={toggleSidebarCollapsed}
              title={sidebarCollapsed ? "展开侧边栏" : "收起侧边栏"}
              className="h-5 px-2 rounded-md hover:bg-black/5 inline-flex items-center gap-1 transition-colors"
            >
              {sidebarCollapsed ? (
                <PanelLeft className="w-3.5 h-3.5" />
              ) : (
                <PanelLeftClose className="w-3.5 h-3.5" />
              )}
              <span>{sidebarCollapsed ? "展开导航" : "收起导航"}</span>
            </button>
          )}

          <button
            type="button"
            onClick={toggleMenuLayout}
            title="切换侧边导航 / 顶部导航"
            className="h-5 px-2 rounded-md hover:bg-black/5 inline-flex items-center gap-1 transition-colors"
          >
            {menuLayout === "side" ? (
              <PanelTop className="w-3.5 h-3.5" />
            ) : (
              <LayoutPanelLeft className="w-3.5 h-3.5" />
            )}
            <span>{menuLayout === "side" ? "顶部导航" : "侧边导航"}</span>
          </button>

          <span className="opacity-35">|</span>

          <button
            type="button"
            onClick={() => setRoute({ page: "plugins" })}
            className="h-5 px-2 rounded-md hover:bg-black/5 inline-flex items-center gap-1 transition-colors tabular-nums"
          >
            <Puzzle className="w-3 h-3" />
            <span>
              已启用插件 {enabledPluginCount}/{plugins.length}
            </span>
          </button>
        </div>

        <div className="truncate opacity-75">
          {getStatusHintForRoute(route.page, activePlugin)}
        </div>
      </footer>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        plugins={plugins}
        onNavigateCore={(page: CoreNavKey) => setRoute({ page })}
        onOpenPlugin={(pluginId) => openPluginById(pluginId)}
        onReloadPlugins={() => void reloadPlugins()}
      />
    </div>
  );
}
