import React, { useEffect, useState } from "react";
import {
  Settings,
  Info,
  FolderOpen,
  Trash2,
  ShieldCheck,
  HardDrive,
  Globe,
  Cpu,
  CheckCircle2,
  Keyboard,
  Loader2,
  AlertCircle,
  Store,
  Plus,
  Copy,
  Check,
  ExternalLink,
  Download,
} from "lucide-react";
import { AppCubeLogo } from "../components/BrandIcons";
import { useToast } from "../components/Toast";
import { AppSettings, AppUpdateCheckResult, MarketSource } from "../types/domain";
import { apiBridge } from "../services/bridge";

export const SettingsView: React.FC = () => {
  const toast = useToast();
  const [dataRoot, setDataRoot] = useState("");
  const [httpProxy, setHttpProxy] = useState("");
  const [closeBehavior, setCloseBehavior] = useState("tray");
  const [autostart, setAutostart] = useState(false);
  const [autostartBusy, setAutostartBusy] = useState(false);
  const [cacheSizeMb, setCacheSizeMb] = useState(0);
  const [marketSources, setMarketSources] = useState<MarketSource[]>([]);
  const [copiedSpec, setCopiedSpec] = useState(false);
  const [saving, setSaving] = useState(false);
  const [clearingCache, setClearingCache] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [activeSection, setActiveSection] = useState("storage");

  const scrollToSection = (id: string) => {
    setActiveSection(id);
    const el = document.getElementById(`settings-${id}`);
    el?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  useEffect(() => {
    let cancelled = false;
    const loadAll = async () => {
      try {
        const [settings, sources, bootEnabled] = await Promise.all([
          apiBridge.getAppSettings(),
          apiBridge.listMarketSources(),
          apiBridge.getAutostartEnabled().catch(() => false),
        ]);
        if (!cancelled) {
          setDataRoot(settings.dataRoot);
          setHttpProxy(settings.httpProxy);
          setCloseBehavior(settings.closeBehavior);
          setCacheSizeMb(settings.cacheSizeMb);
          setMarketSources(sources);
          setAutostart(Boolean(bootEnabled));
        }
      } catch (e) {
        if (!cancelled) {
          setErrorMsg(e instanceof Error ? e.message : String(e));
        }
      }
    };
    void loadAll();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleSave = async () => {
    setErrorMsg(null);
    setSaving(true);
    try {
      const payload: AppSettings = {
        dataRoot: dataRoot.trim(),
        httpProxy: httpProxy.trim(),
        closeBehavior,
        cacheSizeMb,
      };
      const [saved, savedSources] = await Promise.all([
        apiBridge.saveAppSettings(payload),
        apiBridge.saveMarketSources(marketSources),
      ]);
      setDataRoot(saved.dataRoot);
      setHttpProxy(saved.httpProxy);
      setCloseBehavior(saved.closeBehavior);
      setCacheSizeMb(saved.cacheSizeMb);
      setMarketSources(savedSources);
      toast.success("设置与插件市场源已保存");
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErrorMsg(msg);
      toast.error(msg);
    } finally {
      setSaving(false);
    }
  };

  const handleOpenDataDir = async () => {
    setErrorMsg(null);
    try {
      await apiBridge.openDataDir();
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErrorMsg(msg);
      toast.error(msg);
    }
  };

  const handleClearCache = async () => {
    setErrorMsg(null);
    setClearingCache(true);
    try {
      const freedMb = await apiBridge.clearDownloadCache();
      setCacheSizeMb(0);
      toast.success(
        freedMb > 0
          ? `已清理缓存，释放 ${freedMb.toFixed(1)} MB`
          : "当前无残留缓存"
      );
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setErrorMsg(msg);
      toast.error(msg);
    } finally {
      setClearingCache(false);
    }
  };

  const navItems = [
    { id: "storage", label: "数据与缓存", Icon: HardDrive },
    { id: "network", label: "网络代理", Icon: Globe },
    { id: "market", label: "插件市场源", Icon: Store },
    { id: "window", label: "窗口与外观", Icon: ShieldCheck },
  ];

  return (
    <div className="h-full flex flex-col max-w-5xl mx-auto">
      {/* Header */}
      <div
        className="flex items-center justify-between gap-4 pb-4 mb-5 border-b shrink-0"
        style={{ borderColor: "var(--dt-border)" }}
      >
        <div className="flex items-center gap-3.5 min-w-0">
          <div
            className="w-10 h-10 rounded-xl text-white flex items-center justify-center shrink-0 shadow-[0_4px_12px_rgba(37,99,235,0.25)]"
            style={{ backgroundColor: "var(--dt-primary)" }}
          >
            <Settings className="w-5 h-5" />
          </div>
          <div className="min-w-0">
            <h1 className="text-[20px] font-bold tracking-tight" style={{ color: "var(--dt-text)" }}>
              全局设置
            </h1>
            <p className="text-[12.5px] mt-0.5 truncate" style={{ color: "var(--dt-muted)" }}>
              管理应用数据目录、网络代理、插件市场源与界面外观
            </p>
          </div>
        </div>
        <button
          type="button"
          disabled={saving}
          onClick={() => void handleSave()}
          className="h-9 px-4 rounded-xl hover:opacity-95 disabled:opacity-60 text-white text-[13px] font-semibold shadow-[0_4px_12px_rgba(37,99,235,0.24)] inline-flex items-center gap-1.5 shrink-0 transition-all"
          style={{ backgroundColor: "var(--dt-primary)" }}
        >
          {saving ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Check className="w-3.5 h-3.5" />}
          <span>{saving ? "保存中..." : "保存设置"}</span>
        </button>
      </div>

      {errorMsg && (
        <div className="mb-4 px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12.5px] flex items-center gap-2 shrink-0">
          <AlertCircle className="w-4 h-4 shrink-0" />
          <span className="flex-1 break-all">{errorMsg}</span>
        </div>
      )}

      {/* Two-column body: compact anchor sidebar + cards */}
      <div className="flex-1 min-h-0 flex gap-6 overflow-hidden">
        <aside className="hidden md:flex w-44 shrink-0 flex-col gap-1 pt-0.5">
          {navItems.map((item) => {
            const Icon = item.Icon;
            const active = activeSection === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => scrollToSection(item.id)}
                className={`w-full px-3 py-2 rounded-xl text-[12.5px] flex items-center gap-2.5 transition-all text-left border-l-2 ${
                  active ? "font-semibold shadow-[0_1px_2px_rgba(15,23,42,0.03)]" : "border-transparent font-medium hover:opacity-90"
                }`}
                style={
                  active
                    ? {
                        backgroundColor: "var(--dt-primary-soft)",
                        color: "var(--dt-primary)",
                        borderLeftColor: "var(--dt-primary)",
                      }
                    : { color: "var(--dt-muted)" }
                }
              >
                <Icon className="w-4 h-4 shrink-0" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </aside>

        <div className="flex-1 min-w-0 overflow-y-auto pr-1 pb-6 space-y-5">
          {/* Storage & Cache */}
          <section
            id="settings-storage"
            className="rounded-2xl border p-5 space-y-4 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
            style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
          >
            <div className="flex items-center gap-2.5">
              <div
                className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
                style={{ backgroundColor: "var(--dt-primary-soft)", color: "var(--dt-primary)" }}
              >
                <HardDrive className="w-4 h-4" />
              </div>
              <div>
                <h2 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
                  数据与缓存
                </h2>
                <p className="text-[11.5px]" style={{ color: "var(--dt-muted)" }}>
                  插件、开发文档、配置与隔离存储均统一存放在此目录
                </p>
              </div>
            </div>

            <div className="flex gap-2">
              <input
                value={dataRoot}
                readOnly
                className="flex-1 h-9 px-3.5 rounded-xl border font-mono text-[12.5px] outline-none"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              />
              <button
                type="button"
                onClick={() => void handleOpenDataDir()}
                className="h-9 px-3.5 rounded-xl border text-[12.5px] font-medium inline-flex items-center gap-1.5 shrink-0 hover:opacity-85 transition-opacity"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              >
                <FolderOpen className="w-3.5 h-3.5" />
                <span>打开目录</span>
              </button>
            </div>

            <div
              className="flex items-center justify-between gap-3 pt-3.5 border-t"
              style={{ borderColor: "var(--dt-border)" }}
            >
              <div>
                <div className="text-[13px] font-semibold" style={{ color: "var(--dt-text)" }}>
                  临时下载缓存
                </div>
                <div className="text-[12px] mt-0.5" style={{ color: "var(--dt-muted)" }}>
                  当前占用{" "}
                  <span className="font-mono font-semibold" style={{ color: "var(--dt-text)" }}>
                    {cacheSizeMb.toFixed(1)} MB
                  </span>
                </div>
              </div>
              <button
                type="button"
                disabled={clearingCache}
                onClick={() => void handleClearCache()}
                className="h-8 px-3.5 rounded-xl border text-[12px] font-medium inline-flex items-center gap-1.5 hover:bg-[#FEF2F2] hover:text-[#DC2626] hover:border-[#FECACA] disabled:opacity-60 transition-colors"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              >
                {clearingCache ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Trash2 className="w-3.5 h-3.5" />
                )}
                <span>一键清理</span>
              </button>
            </div>
          </section>

          {/* Network Proxy */}
          <section
            id="settings-network"
            className="rounded-2xl border p-5 space-y-3.5 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
            style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
          >
            <div className="flex items-center gap-2.5">
              <div
                className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
                style={{ backgroundColor: "var(--dt-primary-soft)", color: "var(--dt-primary)" }}
              >
                <Globe className="w-4 h-4" />
              </div>
              <div>
                <h2 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
                  网络代理
                </h2>
                <p className="text-[11.5px]" style={{ color: "var(--dt-muted)" }}>
                  用于插件市场拉取、安装包下载、软件检查更新与 GitHub / Gitee 发布
                </p>
              </div>
            </div>

            <input
              value={httpProxy}
              onChange={(e) => setHttpProxy(e.target.value)}
              placeholder="例如 http://127.0.0.1:7890（留空则直连）"
              className="w-full h-9 px-3.5 rounded-xl border font-mono text-[12.5px] outline-none focus:ring-2 focus:ring-[#2563EB]/20 transition-all"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
                color: "var(--dt-text)",
              }}
            />
          </section>

          {/* Market Sources */}
          <section
            id="settings-market"
            className="rounded-2xl border p-5 space-y-4 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
            style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2.5">
                <div className="w-8 h-8 rounded-lg bg-[#F5F3FF] text-[#6D28D9] flex items-center justify-center shrink-0">
                  <Store className="w-4 h-4" />
                </div>
                <div>
                  <h2 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
                    插件市场源
                  </h2>
                  <p className="text-[11.5px]" style={{ color: "var(--dt-muted)" }}>
                    配置一个或多个 <code className="font-mono">registry.json</code> 地址（支持自建市场）
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const spec = await apiBridge.readPluginMarketSpec();
                      await navigator.clipboard.writeText(spec.path);
                      setCopiedSpec(true);
                      toast.success("已复制市场规范文档路径");
                      setTimeout(() => setCopiedSpec(false), 1800);
                    } catch (e) {
                      toast.error(e instanceof Error ? e.message : String(e));
                    }
                  }}
                  className="h-7 px-2.5 rounded-lg bg-[#F5F3FF] hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
                >
                  {copiedSpec ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                  <span>{copiedSpec ? "已复制" : "规范路径"}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void apiBridge.openDocsDir()}
                  className="h-7 px-2.5 rounded-lg border text-[11.5px] font-medium inline-flex items-center gap-1 hover:opacity-85 transition-opacity"
                  style={{
                    backgroundColor: "var(--dt-surface-soft)",
                    borderColor: "var(--dt-border)",
                    color: "var(--dt-text)",
                  }}
                >
                  <FolderOpen className="w-3 h-3" />
                  <span>文档目录</span>
                </button>
              </div>
            </div>

            <div className="space-y-2.5">
              {marketSources.length === 0 ? (
                <div
                  className="p-5 rounded-xl border border-dashed text-center text-[12.5px]"
                  style={{
                    backgroundColor: "var(--dt-surface-soft)",
                    borderColor: "var(--dt-border-strong)",
                    color: "var(--dt-muted)",
                  }}
                >
                  暂未配置市场源，点击下方按钮添加你的 <code className="font-mono">registry.json</code> 地址
                </div>
              ) : (
                marketSources.map((src, idx) => (
                  <div
                    key={src.id || idx}
                    className={`p-3.5 rounded-xl border space-y-2 transition-opacity ${
                      src.enabled ? "" : "opacity-75"
                    }`}
                    style={{
                      backgroundColor: "var(--dt-surface-soft)",
                      borderColor: "var(--dt-border)",
                    }}
                  >
                    <div className="flex items-center gap-2">
                      <input
                        value={src.name}
                        onChange={(e) =>
                          setMarketSources((prev) =>
                            prev.map((item, i) => (i === idx ? { ...item, name: e.target.value } : item))
                          )
                        }
                        placeholder="市场源名称（如 官方市场 / 团队内部市场）"
                        className="flex-1 h-8 px-3 rounded-lg border text-[12.5px] font-medium outline-none focus:ring-2 focus:ring-[#2563EB]/20"
                        style={{
                          backgroundColor: "var(--dt-surface)",
                          borderColor: "var(--dt-border)",
                          color: "var(--dt-text)",
                        }}
                      />
                      <button
                        type="button"
                        onClick={() =>
                          setMarketSources((prev) =>
                            prev.map((item, i) => (i === idx ? { ...item, enabled: !item.enabled } : item))
                          )
                        }
                        className={`h-7 px-2.5 rounded-full text-[11px] font-semibold inline-flex items-center gap-1 shrink-0 transition-colors ${
                          src.enabled
                            ? "bg-[#ECFDF5] text-[#059669] border border-[#A7F3D0]"
                            : "bg-[#F1F5F9] text-[#64748B] border border-[#CBD5E1]"
                        }`}
                      >
                        <span
                          className={`w-1.5 h-1.5 rounded-full ${
                            src.enabled ? "bg-[#059669]" : "bg-[#94A3B8]"
                          }`}
                        />
                        {src.enabled ? "已启用" : "已停用"}
                      </button>
                      <button
                        type="button"
                        onClick={() => setMarketSources((prev) => prev.filter((_, i) => i !== idx))}
                        title="删除此市场源"
                        className="h-7 w-7 rounded-lg hover:bg-[#FEE2E2] text-[#94A3B8] hover:text-[#DC2626] inline-flex items-center justify-center transition-colors shrink-0"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                    <input
                      value={src.url}
                      onChange={(e) =>
                        setMarketSources((prev) =>
                          prev.map((item, i) => (i === idx ? { ...item, url: e.target.value } : item))
                        )
                      }
                      placeholder="https://.../registry.json 或本机绝对路径"
                      className="w-full h-8 px-3 rounded-lg border font-mono text-[12px] outline-none focus:ring-2 focus:ring-[#2563EB]/20"
                      style={{
                        backgroundColor: "var(--dt-surface)",
                        borderColor: "var(--dt-border)",
                        color: "var(--dt-muted)",
                      }}
                    />
                  </div>
                ))
              )}

              <button
                type="button"
                onClick={() =>
                  setMarketSources((prev) => [
                    ...prev,
                    { id: `upstream-${Date.now()}`, name: "", url: "", enabled: true },
                  ])
                }
                className="h-8 px-3.5 rounded-xl border border-dashed text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border-strong)",
                  color: "var(--dt-text)",
                }}
              >
                <Plus className="w-3.5 h-3.5" />
                <span>新增上游市场源</span>
              </button>
            </div>
          </section>

          {/* Window & Theme */}
          <section
            id="settings-window"
            className="rounded-2xl border p-5 space-y-4 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
            style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
          >
            <div className="flex items-center gap-2.5">
              <div
                className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
                style={{ backgroundColor: "var(--dt-primary-soft)", color: "var(--dt-primary)" }}
              >
                <ShieldCheck className="w-4 h-4" />
              </div>
              <div>
                <h2 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
                  窗口与外观
                </h2>
                <p className="text-[11.5px]" style={{ color: "var(--dt-muted)" }}>
                  控制后台常驻行为以及恢复默认界面主题
                </p>
              </div>
            </div>

            <div>
              <label className="block text-[12.5px] font-semibold mb-1.5" style={{ color: "var(--dt-text)" }}>
                点击关闭窗口时的行为
              </label>
              <select
                value={closeBehavior}
                onChange={(e) => setCloseBehavior(e.target.value)}
                className="w-full h-9 px-3.5 rounded-xl border text-[12.5px] outline-none"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              >
                <option value="tray">隐藏到系统托盘以保持后台常驻插件运行（推荐）</option>
                <option value="quit_keep">直接退出应用</option>
              </select>
            </div>

            <div
              className="flex items-center justify-between gap-3 pt-3.5 border-t"
              style={{ borderColor: "var(--dt-border)" }}
            >
              <div>
                <div className="text-[13px] font-semibold" style={{ color: "var(--dt-text)" }}>
                  开机自动启动
                </div>
                <div className="text-[12px] mt-0.5" style={{ color: "var(--dt-muted)" }}>
                  登录系统后自动启动工具箱（并自动拉起声明了 <code className="font-mono">autoStart</code> 的后台插件）
                </div>
              </div>
              <button
                type="button"
                disabled={autostartBusy}
                onClick={async () => {
                  setAutostartBusy(true);
                  try {
                    const next = await apiBridge.setAutostartEnabled(!autostart);
                    setAutostart(next);
                    toast.success(next ? "已开启开机自动启动" : "已关闭开机自动启动");
                  } catch (e) {
                    toast.error(e instanceof Error ? e.message : String(e));
                  } finally {
                    setAutostartBusy(false);
                  }
                }}
                className={`h-7 px-3 rounded-full text-[11.5px] font-semibold inline-flex items-center gap-1.5 shrink-0 transition-colors disabled:opacity-60 ${
                  autostart
                    ? "bg-[#ECFDF5] text-[#059669] border border-[#A7F3D0]"
                    : "bg-[#F1F5F9] text-[#64748B] border border-[#CBD5E1]"
                }`}
              >
                <span
                  className={`w-1.5 h-1.5 rounded-full ${
                    autostart ? "bg-[#059669]" : "bg-[#94A3B8]"
                  }`}
                />
                {autostart ? "已开启" : "已关闭"}
              </button>
            </div>

            <div
              className="flex items-center justify-between gap-3 pt-3.5 border-t"
              style={{ borderColor: "var(--dt-border)" }}
            >
              <div>
                <div className="text-[13px] font-semibold" style={{ color: "var(--dt-text)" }}>
                  界面外观主题
                </div>
                <div className="text-[12px] mt-0.5" style={{ color: "var(--dt-muted)" }}>
                  一键撤销主题插件修改的配色与圆角，恢复默认样式
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  localStorage.removeItem("devtools_host_theme");
                  window.dispatchEvent(
                    new CustomEvent("devtools:host-theme-changed", {
                      detail: { sourcePluginId: "host", tokens: {} },
                    })
                  );
                  toast.success("已恢复默认外观主题");
                }}
                className="h-8 px-3.5 rounded-xl border text-[12px] font-medium hover:opacity-85 transition-opacity shrink-0"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              >
                恢复默认外观
              </button>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};

export const AboutView: React.FC = () => {
  const [checking, setChecking] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<AppUpdateCheckResult | null>(null);

  const handleCheckUpdate = async () => {
    setChecking(true);
    try {
      const res = await apiBridge.checkAppUpdate();
      setUpdateInfo(res);
    } catch (e) {
      setUpdateInfo({
        currentVersion: "0.1.0",
        hasUpdate: false,
        assets: [],
        error: e instanceof Error ? e.message : String(e),
      });
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="h-full flex flex-col max-w-4xl mx-auto">
      {/* Header */}
      <div
        className="flex items-center gap-3.5 pb-4 mb-5 border-b shrink-0"
        style={{ borderColor: "var(--dt-border)" }}
      >
        <div
          className="w-10 h-10 rounded-xl text-white flex items-center justify-center shrink-0 shadow-[0_4px_12px_rgba(37,99,235,0.25)]"
          style={{ backgroundColor: "var(--dt-primary)" }}
        >
          <Info className="w-5 h-5" />
        </div>
        <div>
          <h1 className="text-[20px] font-bold tracking-tight" style={{ color: "var(--dt-text)" }}>
            关于工具箱
          </h1>
          <p className="text-[12.5px] mt-0.5" style={{ color: "var(--dt-muted)" }}>
            版本信息、在线更新检查、微内核架构与常用快捷键
          </p>
        </div>
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto pb-6 space-y-5">
        {/* Hero Card */}
        <section
          className="rounded-2xl border p-6 space-y-4 shadow-[0_2px_12px_rgba(15,23,42,0.04)]"
          style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
        >
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-center gap-4 min-w-0">
              <div
                className="w-16 h-16 rounded-2xl border flex items-center justify-center shrink-0 shadow-sm"
                style={{
                  backgroundColor: "var(--dt-primary-soft)",
                  borderColor: "var(--dt-border)",
                }}
              >
                <AppCubeLogo className="w-11 h-11" />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2.5 flex-wrap">
                  <h2 className="text-[22px] font-bold tracking-tight" style={{ color: "var(--dt-text)" }}>
                    工具箱
                  </h2>
                  <span
                    className="px-2.5 py-0.5 rounded-full text-[11.5px] font-mono font-semibold"
                    style={{
                      backgroundColor: "var(--dt-primary-soft)",
                      color: "var(--dt-primary)",
                    }}
                  >
                    v{updateInfo?.currentVersion || "0.1.0"}
                  </span>
                </div>
                <p className="text-[12.5px] mt-1" style={{ color: "var(--dt-muted)" }}>
                  Pure Microkernel Plugin Host · Rust + Tauri v2 · MIT License
                </p>
              </div>
            </div>

            <button
              type="button"
              disabled={checking}
              onClick={() => void handleCheckUpdate()}
              className="h-9 px-4 rounded-xl hover:opacity-95 disabled:opacity-60 text-white text-[13px] font-semibold shadow-[0_4px_12px_rgba(37,99,235,0.22)] inline-flex items-center gap-1.5 shrink-0 transition-all"
              style={{ backgroundColor: "var(--dt-primary)" }}
            >
              {checking ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  <span>检查中...</span>
                </>
              ) : (
                <>
                  <Download className="w-3.5 h-3.5" />
                  <span>检查更新</span>
                </>
              )}
            </button>
          </div>

          {/* Quick Repo Links */}
          <div
            className="flex flex-wrap items-center gap-2 pt-3 border-t"
            style={{ borderColor: "var(--dt-border)" }}
          >
            <a
              href="https://gitee.com/XiaoLangGittee/DevTools"
              target="_blank"
              rel="noreferrer"
              className="h-7 px-3 rounded-lg border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
                color: "var(--dt-text)",
              }}
            >
              <span className="w-1.5 h-1.5 rounded-full bg-[#C71D23]" />
              <span>Gitee 源码仓库</span>
              <ExternalLink className="w-3 h-3 opacity-60" />
            </a>
            <a
              href="https://github.com/DuZunTianXia/DevTools"
              target="_blank"
              rel="noreferrer"
              className="h-7 px-3 rounded-lg border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
                color: "var(--dt-text)",
              }}
            >
              <span className="w-1.5 h-1.5 rounded-full bg-[#0F172A]" />
              <span>GitHub 源码仓库</span>
              <ExternalLink className="w-3 h-3 opacity-60" />
            </a>
            <a
              href="https://gitee.com/XiaoLangGittee/DevTools-Plugins"
              target="_blank"
              rel="noreferrer"
              className="h-7 px-3 rounded-lg border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
                color: "var(--dt-text)",
              }}
            >
              <Store className="w-3 h-3 opacity-75" />
              <span>官方插件市场</span>
              <ExternalLink className="w-3 h-3 opacity-60" />
            </a>
          </div>

          {updateInfo && updateInfo.error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12.5px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span className="break-all">检查更新失败：{updateInfo.error}</span>
            </div>
          )}

          {updateInfo && !updateInfo.error && !updateInfo.hasUpdate && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#ECFDF5] border border-[#A7F3D0] text-[#065F46] text-[12.5px] flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5 font-medium">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                当前已是最新版本（v{updateInfo.currentVersion}）
                {updateInfo.source ? ` · 检查源：${updateInfo.source}` : ""}
              </span>
              {updateInfo.releaseUrl && (
                <a
                  href={updateInfo.releaseUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="text-[12px] text-[#047857] hover:underline inline-flex items-center gap-1 shrink-0"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Releases
                </a>
              )}
            </div>
          )}

          {updateInfo && !updateInfo.error && updateInfo.hasUpdate && (
            <div className="p-4 rounded-xl bg-[#EFF6FF] border border-[#BFDBFE] space-y-2.5">
              <div className="flex items-center justify-between gap-2">
                <div className="text-[13.5px] font-bold text-[#1E3A8A]">
                  发现新版本：v{updateInfo.latestVersion}
                  {updateInfo.source ? `（${updateInfo.source}）` : ""}
                </div>
                {updateInfo.releaseUrl && (
                  <a
                    href={updateInfo.releaseUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="h-7 px-3 rounded-lg bg-[#2563EB] hover:bg-[#1D4ED8] text-white text-[12px] font-medium inline-flex items-center gap-1"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    前往下载页
                  </a>
                )}
              </div>
              {updateInfo.releaseNotes && (
                <pre className="p-3 rounded-lg bg-white/85 border border-[#DBEAFE] text-[12px] text-[#334155] whitespace-pre-wrap font-sans leading-relaxed max-h-40 overflow-y-auto">
                  {updateInfo.releaseNotes}
                </pre>
              )}
              {updateInfo.assets.length > 0 && (
                <div className="flex flex-wrap gap-2">
                  {updateInfo.assets.map((a) => (
                    <a
                      key={a.downloadUrl}
                      href={a.downloadUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="h-7 px-2.5 rounded-lg bg-white hover:bg-[#F8FAFF] border border-[#BFDBFE] text-[#2563EB] text-[11.5px] font-medium inline-flex items-center gap-1"
                    >
                      <Download className="w-3.5 h-3.5" />
                      <span>
                        {a.name}
                        {a.sizeBytes > 0 ? ` (${(a.sizeBytes / 1048576).toFixed(1)} MB)` : ""}
                      </span>
                    </a>
                  ))}
                </div>
              )}
            </div>
          )}
        </section>

        {/* Architecture highlights */}
        <section
          className="rounded-2xl border p-6 space-y-4 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
          style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
        >
          <div className="flex items-center gap-2.5">
            <div
              className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
              style={{ backgroundColor: "var(--dt-primary-soft)", color: "var(--dt-primary)" }}
            >
              <Cpu className="w-4 h-4" />
            </div>
            <h3 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
              纯插件微内核架构
            </h3>
          </div>
          <p className="text-[13px] leading-relaxed" style={{ color: "var(--dt-muted)" }}>
            主程序仅作为轻量级微内核宿主，所有工具功能均以独立 Manifest v2 插件形式存放在应用数据目录的{" "}
            <code
              className="px-1.5 py-0.5 rounded font-mono text-[11.5px]"
              style={{ backgroundColor: "var(--dt-surface-soft)", color: "var(--dt-text)" }}
            >
              plugins/
            </code>{" "}
            文件夹中，可自由安装、卸载、拖拽排序与扩展。
          </p>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            {[
              { title: "多语言后端", desc: "支持 Rust、Go、Python、Node.js、C++、Shell 常驻 JSON-RPC 2.0 通信" },
              { title: "双端生态", desc: "原生兼容 GitHub 与 Gitee 市场索引、一键双端发布与社区申请审核" },
              { title: "安全与原子性", desc: "SHA-256 校验、三阶段回滚式原子替换、受控权限网关与沙箱 iframe" },
            ].map((item) => (
              <div
                key={item.title}
                className="p-3.5 rounded-xl border space-y-1"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                }}
              >
                <div className="text-[12.5px] font-bold" style={{ color: "var(--dt-text)" }}>
                  {item.title}
                </div>
                <div className="text-[11.5px] leading-relaxed" style={{ color: "var(--dt-muted)" }}>
                  {item.desc}
                </div>
              </div>
            ))}
          </div>
        </section>

        {/* Keyboard shortcuts */}
        <section
          className="rounded-2xl border p-6 space-y-4 shadow-[0_2px_10px_rgba(15,23,42,0.03)]"
          style={{ backgroundColor: "var(--dt-surface)", borderColor: "var(--dt-border)" }}
        >
          <div className="flex items-center gap-2.5">
            <div
              className="w-8 h-8 rounded-lg flex items-center justify-center shrink-0"
              style={{ backgroundColor: "var(--dt-primary-soft)", color: "var(--dt-primary)" }}
            >
              <Keyboard className="w-4 h-4" />
            </div>
            <h3 className="text-[14.5px] font-bold" style={{ color: "var(--dt-text)" }}>
              常用快捷键
            </h3>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-[12.5px]">
            {[
              { key: "Ctrl + K", desc: "打开全局命令面板，快速切换插件" },
              { key: "Ctrl + ,", desc: "打开全局设置" },
            ].map((item) => (
              <div
                key={item.key}
                className="flex items-center justify-between px-4 py-3 rounded-xl border"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                }}
              >
                <span style={{ color: "var(--dt-muted)" }}>{item.desc}</span>
                <kbd
                  className="px-2 py-0.5 rounded-md border font-mono text-[11.5px] font-semibold shadow-[0_1px_0_rgba(15,23,42,0.06)]"
                  style={{
                    backgroundColor: "var(--dt-surface)",
                    borderColor: "var(--dt-border-strong)",
                    color: "var(--dt-text)",
                  }}
                >
                  {item.key}
                </kbd>
              </div>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
};
