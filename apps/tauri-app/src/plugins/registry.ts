import React from "react";
import {
  LayoutGrid,
  Network,
  Send,
  Table2,
  Puzzle,
  Settings,
  Info,
  Terminal,
  Code2,
  Wrench,
} from "lucide-react";
import { PluginRecord } from "../types/domain";

export type CoreNavKey = "plugins" | "settings" | "about";

export interface NavItemDef {
  id: string;
  label: string;
  Icon: React.ElementType;
  target:
    | { kind: "core"; page: CoreNavKey }
    | { kind: "plugin_ui"; pluginId: string };
  badgeCount?: number;
}

export function resolvePluginIcon(iconName?: string | null): React.ElementType {
  const raw = (iconName || "").trim();
  switch (raw.toLowerCase()) {
    case "grid":
      return LayoutGrid;
    case "network":
      return Network;
    case "send":
      return Send;
    case "database":
      return Table2;
    case "terminal":
      return Terminal;
    case "code":
      return Code2;
    case "wrench":
      return Wrench;
    case "":
    case "puzzle":
      return Puzzle;
    default: {
      const CustomIcon: React.FC<{ className?: string }> = ({ className }) =>
        React.createElement(
          "span",
          {
            className: `inline-flex items-center justify-center leading-none select-none ${className ?? ""}`,
            style: { fontSize: "0.95em" },
          },
          raw
        );
      return CustomIcon;
    }
  }
}

export const SECONDARY_NAV: NavItemDef[] = [
  {
    id: "core:settings",
    label: "全局设置",
    Icon: Settings,
    target: { kind: "core", page: "settings" },
  },
  {
    id: "core:about",
    label: "关于",
    Icon: Info,
    target: { kind: "core", page: "about" },
  },
];

export const PERMISSION_META: Record<
  string,
  { label: string; tone: "blue" | "amber" | "rose" | "emerald" | "slate" }
> = {
  "fs:read": { label: "文件读取", tone: "slate" },
  "fs:write": { label: "文件写入", tone: "amber" },
  "env:write": { label: "环境变量写入", tone: "rose" },
  "process:list": { label: "进程枚举", tone: "slate" },
  "process:spawn": { label: "子进程启动", tone: "amber" },
  "process:kill": { label: "进程终止", tone: "rose" },
  "net:inspect": { label: "端口扫描", tone: "blue" },
  "net:download": { label: "远程下载", tone: "blue" },
  "http:request": { label: "HTTP 请求", tone: "blue" },
  "db:connect": { label: "数据库连接", tone: "blue" },
  "redis:connect": { label: "Redis 连接", tone: "blue" },
  "nav:open": { label: "跨插件跳转", tone: "blue" },
  "rpc:stdio": { label: "Stdio JSON-RPC", tone: "emerald" },
  "text:transform": { label: "文本处理", tone: "emerald" },
  "storage:local": { label: "独立本地存储", tone: "emerald" },
  "system:info": { label: "系统信息", tone: "slate" },
  "process:exec": { label: "命令执行", tone: "rose" },
  "shell:open": { label: "打开目录", tone: "amber" },
  "plugins:discover": { label: "发现其他插件", tone: "blue" },
  "plugins:call": { label: "跨插件联动调用", tone: "emerald" },
  "events:bus": { label: "插件事件总线", tone: "blue" },
  "ui:theme": { label: "界面主题换肤", tone: "amber" },
  "tray:menu": { label: "系统托盘菜单", tone: "amber" },
  "background:daemon": { label: "后台自启守护", tone: "rose" },
  "system:autostart": { label: "开机自启控制", tone: "rose" },
  "notify:send": { label: "系统通知推送", tone: "blue" },
  "process:admin": { label: "管理员提权执行", tone: "rose" },
  "window:open": { label: "独立悬浮窗", tone: "amber" },
};

export const PLATFORM_LABELS: Record<string, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
  "*": "全平台",
};

/**
 * Dynamically build top/side primary navigation strictly from enabled UI plugins on disk,
 * followed by the always-available Plugin Center.
 */
export function buildPrimaryNav(plugins: PluginRecord[]): NavItemDef[] {
  const items: NavItemDef[] = [];

  for (const plugin of plugins) {
    if (!plugin.enabled || !plugin.ui?.entry) continue;
    const label = (plugin.navLabel || plugin.name).trim();
    if (!label) continue;

    items.push({
      id: `plugin:${plugin.id}`,
      label,
      Icon: resolvePluginIcon(plugin.icon),
      target: { kind: "plugin_ui", pluginId: plugin.id },
    });
  }

  const externalEnabledCount = plugins.filter(
    (p) => !p.builtin && p.enabled
  ).length;

  items.push({
    id: "core:plugins",
    label: "插件中心",
    Icon: Puzzle,
    target: { kind: "core", page: "plugins" },
    badgeCount: externalEnabledCount > 0 ? externalEnabledCount : undefined,
  });

  return items;
}

export function getStatusHintForRoute(
  page: string,
  activePlugin?: PluginRecord
): string {
  if (page === "plugin_ui" && activePlugin) {
    return `插件运行中：${activePlugin.name} (${activePlugin.id} v${activePlugin.version}) · 受 DevToolsHost 权限网关保护`;
  }
  if (page === "plugins") {
    return "微内核插件中心 · 所有工具均作为独立插件从应用数据目录动态发现与加载";
  }
  if (page === "settings") {
    return "配置全局应用数据目录、网络代理与窗口关闭行为";
  }
  if (page === "about") {
    return "工具箱 · 纯插件微内核架构（Rust + Tauri v2）";
  }
  return "工具箱 · 微内核插件宿主";
}
