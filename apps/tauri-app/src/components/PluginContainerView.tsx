import React, { useEffect, useMemo, useRef, useState } from "react";
import { AlertCircle, RefreshCw } from "lucide-react";
import { PluginRecord } from "../types/domain";
import { apiBridge } from "../services/bridge";
import { ToastTone, useToast } from "./Toast";

export interface PluginContainerViewProps {
  plugin: PluginRecord;
  reloadVersion?: number;
  launchParams?: Record<string, unknown> | null;
  onOpenPlugin: (pluginId: string, params?: Record<string, unknown>) => void;
  onOpenServiceDetail?: (serviceId: string) => void;
}

function buildInjectedHead(
  plugin: PluginRecord,
  launchParams?: Record<string, unknown> | null
): string {
  const ctxPayload = JSON.stringify({
    pluginId: plugin.id,
    name: plugin.name,
    version: plugin.version,
    permissions: plugin.permissions,
    launchParams: launchParams ?? null,
    hostApiVersion: "2.0",
  });

  return `
<style id="devtools-host-tokens">
  :root {
    --dt-bg: #F2F6FC;
    --dt-surface: #FFFFFF;
    --dt-surface-soft: #F8FAFC;
    --dt-border: #E5ECF6;
    --dt-border-strong: #DCE6F5;
    --dt-primary: #1A73F8;
    --dt-primary-hover: #1565D8;
    --dt-primary-soft: #EBF3FF;
    --dt-text: #1E293B;
    --dt-muted: #64748B;
    --dt-subtle: #94A3B8;
    --dt-green: #059669;
    --dt-green-soft: #ECFDF5;
    --dt-red: #DC2626;
    --dt-red-soft: #FEF2F2;
    --dt-amber: #D97706;
    --dt-amber-soft: #FFFBEB;
  }
  * { box-sizing: border-box; }
  html, body {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    background: var(--dt-surface);
    color: var(--dt-text);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei UI", Roboto, sans-serif;
    font-size: 13px;
    -webkit-font-smoothing: antialiased;
  }
  ::-webkit-scrollbar { width: 6px; height: 6px; }
  ::-webkit-scrollbar-thumb { background: #CBD5E1; border-radius: 999px; }
  ::-webkit-scrollbar-track { background: transparent; }
</style>
<script id="devtools-host-sdk">
(function() {
  const CHANNEL = "devtools-plugin-v2";
  let seq = 0;
  const pending = new Map();
  const listeners = new Set();
  const context = ${ctxPayload};

  window.addEventListener("message", function(ev) {
    const msg = ev.data;
    if (!msg || msg.channel !== CHANNEL) return;
    if (msg.type === "response" && pending.has(msg.requestId)) {
      const entry = pending.get(msg.requestId);
      pending.delete(msg.requestId);
      if (msg.ok) entry.resolve(msg.data);
      else entry.reject(new Error(msg.error || "Host call failed"));
    } else if (msg.type === "event") {
      if (msg.eventName === "launch_params") {
        context.launchParams = msg.payload || null;
      }
      listeners.forEach(function(fn) {
        try { fn(msg.eventName, msg.payload); } catch (e) {}
      });
    }
  });

  function sendRequest(kind, method, params) {
    return new Promise(function(resolve, reject) {
      const requestId = "req_" + (++seq) + "_" + Date.now();
      pending.set(requestId, { resolve, reject });
      window.parent.postMessage({
        channel: CHANNEL,
        type: "request",
        requestId: requestId,
        kind: kind,
        method: method,
        params: params || {}
      }, "*");
    });
  }

  function sendToast(message, toneOrOpts, extraOpts) {
    var payload = { message: String(message == null ? "" : message), tone: "info" };
    if (typeof toneOrOpts === "string") {
      payload.tone = toneOrOpts;
      if (extraOpts && typeof extraOpts === "object") {
        if (extraOpts.title) payload.title = String(extraOpts.title);
        if (typeof extraOpts.durationMs === "number") payload.durationMs = extraOpts.durationMs;
      } else if (typeof extraOpts === "string") {
        payload.title = extraOpts;
      }
    } else if (toneOrOpts && typeof toneOrOpts === "object") {
      if (toneOrOpts.tone) payload.tone = String(toneOrOpts.tone);
      if (toneOrOpts.type) payload.tone = String(toneOrOpts.type);
      if (toneOrOpts.title) payload.title = String(toneOrOpts.title);
      if (typeof toneOrOpts.durationMs === "number") payload.durationMs = toneOrOpts.durationMs;
    }
    return sendRequest("host_call", "ui.toast", payload);
  }
  sendToast.success = function(message, titleOrOpts) { return sendToast(message, "success", titleOrOpts); };
  sendToast.error = function(message, titleOrOpts) { return sendToast(message, "error", titleOrOpts); };
  sendToast.warning = function(message, titleOrOpts) { return sendToast(message, "warning", titleOrOpts); };
  sendToast.info = function(message, titleOrOpts) { return sendToast(message, "info", titleOrOpts); };

  window.DevToolsHost = {
    getContext: function() { return context; },
    call: function(method, params) {
      return sendRequest("host_call", method, params || {});
    },
    invokeBackend: function(action, input) {
      return sendRequest("backend_call", action, { input: input == null ? "" : String(input) });
    },
    openPlugin: function(targetPluginId, params) {
      return sendRequest("host_call", "nav.openPlugin", { pluginId: targetPluginId, params: params || {} });
    },
    copyText: function(text) {
      return sendRequest("host_call", "clipboard.write", { text: String(text || "") });
    },
    settings: {
      getAll: function() { return sendRequest("host_call", "settings.getAll", {}); },
      get: function(key) { return sendRequest("host_call", "settings.get", { key: String(key) }); },
      set: function(key, value) { return sendRequest("host_call", "settings.set", { key: String(key), value: value }); }
    },
    plugins: {
      list: function() { return sendRequest("host_call", "plugins.list", {}); },
      invoke: function(targetPluginId, actionId, input) {
        return sendRequest("host_call", "plugins.invoke", {
          pluginId: String(targetPluginId),
          actionId: String(actionId),
          input: input == null ? "" : input
        });
      },
      open: function(targetPluginId, params) {
        return sendRequest("host_call", "nav.openPlugin", { pluginId: targetPluginId, params: params || {} });
      }
    },
    events: {
      emit: function(eventName, payload) {
        return sendRequest("host_call", "events.emit", { eventName: String(eventName), payload: payload === undefined ? null : payload });
      }
    },
    storage: {
      get: function(key) { return sendRequest("host_call", "storage.get", { key: String(key) }); },
      set: function(key, value) { return sendRequest("host_call", "storage.set", { key: String(key), value: value }); },
      delete: function(key) { return sendRequest("host_call", "storage.delete", { key: String(key) }); },
      list: function() { return sendRequest("host_call", "storage.list", {}); }
    },
    fs: {
      readText: function(path) { return sendRequest("host_call", "fs.readText", { path: String(path) }); },
      writeText: function(path, content) { return sendRequest("host_call", "fs.writeText", { path: String(path), content: String(content == null ? "" : content) }); },
      listDir: function(path) { return sendRequest("host_call", "fs.listDir", { path: String(path) }); },
      exists: function(path) { return sendRequest("host_call", "fs.exists", { path: String(path) }); }
    },
    exec: function(program, args, cwd) {
      return sendRequest("host_call", "process.exec", { program: String(program), args: args || [], cwd: cwd || undefined });
    },
    execElevated: function(program, args, cwd) {
      return sendRequest("host_call", "process.execElevated", { program: String(program), args: args || [], cwd: cwd || undefined });
    },
    window: {
      open: function(opts) { return sendRequest("host_call", "window.open", opts || {}); },
      close: function(label) { return sendRequest("host_call", "window.close", { label: String(label || "") }); }
    },
    ui: {
      toast: sendToast,
      getTheme: function() { return sendRequest("host_call", "ui.getTheme", {}); },
      applyTheme: function(tokens) { return sendRequest("host_call", "ui.applyTheme", { tokens: tokens || {} }); },
      resetTheme: function() { return sendRequest("host_call", "ui.resetTheme", {}); }
    },
    toast: sendToast,
    notify: function(title, body) {
      return sendRequest("host_call", "notify.send", { title: String(title || ""), body: String(body || "") });
    },
    system: {
      info: function() { return sendRequest("host_call", "system.info", {}); },
      getAutostart: function() { return sendRequest("host_call", "system.autostart.get", {}); },
      setAutostart: function(enabled) { return sendRequest("host_call", "system.autostart.set", { enabled: Boolean(enabled) }); }
    },
    tray: {
      setItems: function(items) { return sendRequest("host_call", "tray.setItems", { items: Array.isArray(items) ? items : [] }); }
    },
    onEvent: function(fn) {
      listeners.add(fn);
      return function() { listeners.delete(fn); };
    }
  };
})();
</script>`;
}

function injectSdkIntoHtml(
  rawHtml: string,
  plugin: PluginRecord,
  launchParams?: Record<string, unknown> | null
): string {
  const injected = buildInjectedHead(plugin, launchParams);
  if (rawHtml.includes("</head>")) {
    return rawHtml.replace("</head>", `${injected}\n</head>`);
  }
  if (rawHtml.includes("<head>")) {
    return rawHtml.replace("<head>", `<head>\n${injected}`);
  }
  return `<!DOCTYPE html><html><head><meta charset="utf-8" />${injected}</head><body>${rawHtml}</body></html>`;
}

export const PluginContainerView: React.FC<PluginContainerViewProps> = ({
  plugin,
  reloadVersion = 0,
  launchParams,
  onOpenPlugin,
  onOpenServiceDetail,
}) => {
  const iframeRef = useRef<HTMLIFrameElement | null>(null);
  const hostToast = useToast();
  const [rawHtml, setRawHtml] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadNonce, setReloadNonce] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    apiBridge
      .readPluginUiHtml(plugin.id)
      .then((html) => {
        if (!cancelled) {
          setRawHtml(html);
          setLoading(false);
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setError(e instanceof Error ? e.message : String(e));
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [plugin.id, reloadVersion, reloadNonce]);

  const srcDoc = useMemo(() => {
    if (!rawHtml) return "";
    return injectSdkIntoHtml(rawHtml, plugin, launchParams);
    // Keep launchParams out of srcDoc deps so updates flow via postMessage without reloading iframe
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rawHtml, plugin.id, plugin.version, reloadVersion, reloadNonce]);

  // Push updated launchParams into mounted iframe
  useEffect(() => {
    if (!launchParams || !iframeRef.current?.contentWindow) return;
    iframeRef.current.contentWindow.postMessage(
      {
        channel: "devtools-plugin-v2",
        type: "event",
        eventName: "launch_params",
        payload: launchParams,
      },
      "*"
    );
  }, [launchParams]);

  // Forward global inter-plugin EventBus & live settings updates into iframe
  useEffect(() => {
    const onBusEvent = (ev: Event) => {
      const detail = (ev as CustomEvent<{ sourcePluginId: string; eventName: string; payload: unknown }>).detail;
      if (!detail || !iframeRef.current?.contentWindow) return;
      iframeRef.current.contentWindow.postMessage(
        {
          channel: "devtools-plugin-v2",
          type: "event",
          eventName: detail.eventName,
          payload: {
            sourcePluginId: detail.sourcePluginId,
            data: detail.payload,
          },
        },
        "*"
      );
    };
    const onSettingsChanged = (ev: Event) => {
      const detail = (ev as CustomEvent<{ pluginId: string; settings: Record<string, unknown> }>).detail;
      if (!detail || detail.pluginId !== plugin.id || !iframeRef.current?.contentWindow) return;
      iframeRef.current.contentWindow.postMessage(
        {
          channel: "devtools-plugin-v2",
          type: "event",
          eventName: "settings_changed",
          payload: detail.settings,
        },
        "*"
      );
    };
    const onThemeChanged = (ev: Event) => {
      const detail = (ev as CustomEvent<{ tokens: Record<string, string> }>).detail;
      if (!detail || !iframeRef.current?.contentWindow) return;
      iframeRef.current.contentWindow.postMessage(
        {
          channel: "devtools-plugin-v2",
          type: "event",
          eventName: "theme_changed",
          payload: detail.tokens,
        },
        "*"
      );
    };
    window.addEventListener("devtools:plugin-bus", onBusEvent);
    window.addEventListener("devtools:plugin-settings-changed", onSettingsChanged);
    window.addEventListener("devtools:host-theme-changed", onThemeChanged);
    let unlistenTray: (() => void) | null = null;
    let unlistenBus: (() => void) | null = null;
    let unlistenReload: (() => void) | null = null;
    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      void import("@tauri-apps/api/event").then(({ listen }) => {
        void listen("plugins-reloaded", () => {
          setReloadNonce((n) => n + 1);
        }).then((fn) => {
          unlistenReload = fn;
        });

        void listen<{ pluginId: string; itemId: string }>("tray-menu-click", (ev) => {
          if (ev.payload?.pluginId === plugin.id && iframeRef.current?.contentWindow) {
            iframeRef.current.contentWindow.postMessage(
              {
                channel: "devtools-plugin-v2",
                type: "event",
                eventName: "tray_menu_click",
                payload: { itemId: ev.payload.itemId },
              },
              "*"
            );
          }
        }).then((fn) => {
          unlistenTray = fn;
        });

        void listen<{ sourcePluginId: string; eventName: string; payload: unknown }>(
          "plugin-bus-event",
          (ev) => {
            if (!ev.payload || !iframeRef.current?.contentWindow) return;
            iframeRef.current.contentWindow.postMessage(
              {
                channel: "devtools-plugin-v2",
                type: "event",
                eventName: ev.payload.eventName,
                payload: {
                  sourcePluginId: ev.payload.sourcePluginId,
                  data: ev.payload.payload,
                },
              },
              "*"
            );
          }
        ).then((fn) => {
          unlistenBus = fn;
        });
      });
    }
    return () => {
      window.removeEventListener("devtools:plugin-bus", onBusEvent);
      window.removeEventListener("devtools:plugin-settings-changed", onSettingsChanged);
      window.removeEventListener("devtools:host-theme-changed", onThemeChanged);
      if (unlistenTray) unlistenTray();
      if (unlistenBus) unlistenBus();
      if (unlistenReload) unlistenReload();
    };
  }, [plugin.id]);

  // Host message bridge
  useEffect(() => {
    const onMessage = async (ev: MessageEvent) => {
      if (ev.source !== iframeRef.current?.contentWindow) return;
      const msg = ev.data;
      if (!msg || msg.channel !== "devtools-plugin-v2" || msg.type !== "request") {
        return;
      }

      const reply = (ok: boolean, data?: unknown, errMsg?: string) => {
        iframeRef.current?.contentWindow?.postMessage(
          {
            channel: "devtools-plugin-v2",
            type: "response",
            requestId: msg.requestId,
            ok,
            data: ok ? data : null,
            error: ok ? null : errMsg || "执行失败",
          },
          "*"
        );
      };

      try {
        if (msg.kind === "backend_call") {
          const res = await apiBridge.invokePluginAction(
            plugin.id,
            String(msg.method || ""),
            String(msg.params?.input ?? "")
          );
          reply(true, res);
          return;
        }

        if (msg.kind === "host_call") {
          const method = String(msg.method || "");
          const params = (msg.params || {}) as Record<string, unknown>;

          if (method === "clipboard.write") {
            await navigator.clipboard.writeText(String(params.text ?? ""));
            reply(true, { copied: true });
            return;
          }

          if (method === "nav.openPlugin") {
            if (!plugin.permissions.includes("nav:open")) {
              reply(false, null, "权限拒绝：插件未声明 nav:open 权限");
              return;
            }
            const targetId = String(params.pluginId || "");
            const targetParams =
              (params.params as Record<string, unknown> | undefined) ?? undefined;
            if (targetId === "devtools.env-manager" && targetParams?.serviceId && onOpenServiceDetail) {
              onOpenServiceDetail(String(targetParams.serviceId));
            } else if (targetId) {
              onOpenPlugin(targetId, targetParams);
            }
            reply(true, { navigated: true });
            return;
          }

          if (method === "events.emit") {
            if (!plugin.permissions.includes("events:bus") && !plugin.permissions.includes("*")) {
              reply(false, null, "权限拒绝：插件未声明 events:bus 权限");
              return;
            }
            const eventName = String(params.eventName || "").trim();
            if (!eventName) {
              reply(false, null, "缺少 eventName 参数");
              return;
            }
            if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
              await apiBridge.emitPluginBusEvent(
                plugin.id,
                eventName,
                params.payload ?? null
              );
            } else {
              window.dispatchEvent(
                new CustomEvent("devtools:plugin-bus", {
                  detail: {
                    sourcePluginId: plugin.id,
                    eventName,
                    payload: params.payload ?? null,
                  },
                })
              );
            }
            reply(true, { emitted: true, eventName });
            return;
          }

          if (method === "ui.toast") {
            const rawMsg = String(params.message ?? "").trim();
            if (!rawMsg) {
              reply(false, null, "缺少 message 参数");
              return;
            }
            const rawTone = String(params.tone ?? params.type ?? "info").toLowerCase();
            const tone: ToastTone =
              rawTone === "success" || rawTone === "error" || rawTone === "warning" || rawTone === "info"
                ? rawTone
                : "info";
            const title =
              typeof params.title === "string" && params.title.trim()
                ? params.title.trim().slice(0, 80)
                : undefined;
            const rawDuration = typeof params.durationMs === "number" ? params.durationMs : undefined;
            const durationMs =
              rawDuration !== undefined
                ? Math.min(10000, Math.max(1200, rawDuration))
                : undefined;
            hostToast.push(tone, rawMsg.slice(0, 400), title, durationMs);
            reply(true, { shown: true, tone });
            return;
          }

          if (method === "ui.getTheme") {
            try {
              const saved = localStorage.getItem("devtools_host_theme");
              reply(true, saved ? JSON.parse(saved) : {});
            } catch {
              reply(true, {});
            }
            return;
          }

          if (method === "ui.applyTheme") {
            if (!plugin.permissions.includes("ui:theme") && !plugin.permissions.includes("*")) {
              reply(false, null, "权限拒绝：插件未声明 ui:theme 权限");
              return;
            }
            const ALLOWED_KEYS = new Set([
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
            ]);
            const rawTokens = (params.tokens || {}) as Record<string, unknown>;
            const safeTokens: Record<string, string> = {};
            for (const [k, v] of Object.entries(rawTokens)) {
              const key = k.replace(/^--dt-/, "").trim();
              if (!ALLOWED_KEYS.has(key)) continue;
              const val = String(v ?? "").trim();
              if (!val || val.length > 80 || /[;{}<>()\\]|url\s*\(/i.test(val)) continue;
              safeTokens[key] = val;
            }
            localStorage.setItem("devtools_host_theme", JSON.stringify(safeTokens));
            window.dispatchEvent(
              new CustomEvent("devtools:host-theme-changed", {
                detail: { sourcePluginId: plugin.id, tokens: safeTokens },
              })
            );
            reply(true, { applied: true, tokens: safeTokens });
            return;
          }

          if (method === "window.open") {
            const label = await apiBridge.openPluginWindow({
              pluginId: plugin.id,
              label: typeof params.label === "string" ? params.label : undefined,
              title: typeof params.title === "string" ? params.title : undefined,
              width: typeof params.width === "number" ? params.width : undefined,
              height: typeof params.height === "number" ? params.height : undefined,
              alwaysOnTop: Boolean(params.alwaysOnTop),
              decorations: params.decorations !== false,
            });
            reply(true, { opened: true, label });
            return;
          }

          if (method === "window.close") {
            await apiBridge.closePluginWindow(plugin.id, String(params.label || ""));
            reply(true, { closed: true });
            return;
          }

          if (method === "tray.setItems") {
            const rawItems = Array.isArray(params.items) ? params.items : [];
            const cleanItems = rawItems
              .map((it) => ({
                id: String((it as { id?: unknown })?.id || "").trim(),
                label: String((it as { label?: unknown })?.label || "").trim(),
              }))
              .filter((it) => it.id && it.label);
            await apiBridge.setPluginTrayItems(plugin.id, cleanItems);
            reply(true, { updated: true, count: cleanItems.length });
            return;
          }

          if (method === "ui.resetTheme") {
            if (!plugin.permissions.includes("ui:theme") && !plugin.permissions.includes("*")) {
              reply(false, null, "权限拒绝：插件未声明 ui:theme 权限");
              return;
            }
            localStorage.removeItem("devtools_host_theme");
            window.dispatchEvent(
              new CustomEvent("devtools:host-theme-changed", {
                detail: { sourcePluginId: plugin.id, tokens: {} },
              })
            );
            reply(true, { reset: true });
            return;
          }

          const result = await apiBridge.pluginHostCall(
            plugin.id,
            method,
            params
          );
          reply(true, result);
          return;
        }

        reply(false, null, `不支持的请求类型: ${String(msg.kind)}`);
      } catch (e) {
        reply(false, null, e instanceof Error ? e.message : String(e));
      }
    };

    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [plugin.id, plugin.permissions, onOpenPlugin, onOpenServiceDetail, hostToast]);

  if (loading) {
    return (
      <div className="h-full flex items-center justify-center text-[13px] text-[#64748B] gap-2">
        <RefreshCw className="w-4 h-4 animate-spin text-[#1A73F8]" />
        <span>正在加载插件「{plugin.name}」...</span>
      </div>
    );
  }

  if (error) {
    return (
      <div className="h-full flex flex-col items-center justify-center gap-3 p-6 text-center">
        <div className="w-10 h-10 rounded-xl bg-[#FEF2F2] text-[#DC2626] flex items-center justify-center">
          <AlertCircle className="w-5 h-5" />
        </div>
        <div className="text-[14px] font-semibold text-[#1E293B]">
          无法加载插件界面：{plugin.name}
        </div>
        <div className="text-[12px] text-[#B91C1C] max-w-lg font-mono bg-[#FEF2F2] border border-[#FECACA] rounded-lg px-3 py-2">
          {error}
        </div>
        <button
          type="button"
          onClick={() => setReloadNonce((n) => n + 1)}
          className="h-8 px-3.5 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12.5px] font-medium inline-flex items-center gap-1.5"
        >
          <RefreshCw className="w-3.5 h-3.5" />
          <span>重试加载</span>
        </button>
      </div>
    );
  }

  return (
    <iframe
      ref={iframeRef}
      key={`${plugin.id}-${reloadVersion}-${reloadNonce}`}
      title={plugin.name}
      srcDoc={srcDoc}
      sandbox="allow-scripts allow-forms allow-modals allow-downloads"
      className="w-full h-full border-0 bg-white block"
    />
  );
};
