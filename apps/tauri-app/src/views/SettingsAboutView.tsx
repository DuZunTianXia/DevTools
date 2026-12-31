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
import { AppSettings, AppUpdateCheckResult, MarketSource } from "../types/domain";
import { apiBridge } from "../services/bridge";

export const SettingsView: React.FC = () => {
  const [dataRoot, setDataRoot] = useState("");
  const [httpProxy, setHttpProxy] = useState("");
  const [closeBehavior, setCloseBehavior] = useState("tray");
  const [cacheSizeMb, setCacheSizeMb] = useState(0);
  const [marketSources, setMarketSources] = useState<MarketSource[]>([]);
  const [copiedSpec, setCopiedSpec] = useState(false);
  const [saving, setSaving] = useState(false);
  const [clearingCache, setClearingCache] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 2200);
  };

  useEffect(() => {
    let cancelled = false;
    const loadAll = async () => {
      try {
        const [settings, sources] = await Promise.all([
          apiBridge.getAppSettings(),
          apiBridge.listMarketSources(),
        ]);
        if (!cancelled) {
          setDataRoot(settings.dataRoot);
          setHttpProxy(settings.httpProxy);
          setCloseBehavior(settings.closeBehavior);
          setCacheSizeMb(settings.cacheSizeMb);
          setMarketSources(sources);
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
      showToast("设置与插件市场上游源已持久化保存");
    } catch (e) {
      setErrorMsg(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleOpenDataDir = async () => {
    setErrorMsg(null);
    try {
      await apiBridge.openDataDir();
    } catch (e) {
      setErrorMsg(e instanceof Error ? e.message : String(e));
    }
  };

  const handleClearCache = async () => {
    setErrorMsg(null);
    setClearingCache(true);
    try {
      const freedMb = await apiBridge.clearDownloadCache();
      setCacheSizeMb(0);
      showToast(
        freedMb > 0
          ? `已清理缓存，释放 ${freedMb.toFixed(1)} MB`
          : "当前无残留缓存"
      );
    } catch (e) {
      setErrorMsg(e instanceof Error ? e.message : String(e));
    } finally {
      setClearingCache(false);
    }
  };

  return (
    <div className="h-full flex flex-col">
      <div className="flex items-center justify-between pb-5 shrink-0">
        <div className="flex items-center gap-3.5">
          <Settings className="w-8 h-8 text-[#1A73F8] stroke-[2.1]" />
          <div>
            <h1 className="text-[22px] font-bold text-[#1E293B]">全局设置</h1>
            <p className="text-[13px] text-[#64748B] mt-0.5">
              配置应用数据目录、默认网络代理与窗口关闭行为
            </p>
          </div>
        </div>
        <button
          type="button"
          disabled={saving}
          onClick={() => void handleSave()}
          className="px-4 py-2 rounded-lg bg-[#1A73F8] hover:bg-[#1563D8] disabled:opacity-60 text-white text-[13.5px] font-medium shadow-[0_2px_8px_rgba(26,115,248,0.28)] inline-flex items-center gap-1.5"
        >
          {saving && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
          <span>{saving ? "保存中..." : "保存设置"}</span>
        </button>
      </div>

      {errorMsg && (
        <div className="mb-4 max-w-3xl px-3.5 py-2.5 rounded-lg bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12.5px] flex items-center gap-2 shrink-0">
          <AlertCircle className="w-4 h-4 shrink-0" />
          <span className="flex-1">{errorMsg}</span>
        </div>
      )}

      <div className="flex-1 overflow-y-auto pr-1 space-y-4 max-w-3xl">
        <section className="bg-white rounded-xl border border-[#E6EDF7] p-5 space-y-4">
          <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
            <HardDrive className="w-4 h-4 text-[#1A73F8]" />
            应用数据目录与缓存
          </div>

          <div>
            <label className="block text-[13px] font-semibold text-[#334155] mb-1.5">
              统一数据根目录（插件、开发文档、插件配置与存储均位于此目录）
            </label>
            <div className="flex gap-2">
              <input
                value={dataRoot}
                readOnly
                className="flex-1 px-3.5 py-2 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] font-mono text-[13px] text-[#334155]"
              />
              <button
                type="button"
                onClick={() => void handleOpenDataDir()}
                className="px-3.5 py-2 rounded-lg bg-[#F4F7FB] hover:bg-[#E7EFFA] border border-[#E2E8F0] text-[13px] text-[#334155] flex items-center gap-1.5"
              >
                <FolderOpen className="w-4 h-4" />
                打开目录
              </button>
            </div>
          </div>

          <div className="flex items-center justify-between pt-2 border-t border-[#F1F5F9]">
            <div>
              <div className="text-[13.5px] font-medium text-[#1E293B]">
                临时下载缓存
              </div>
              <div className="text-[12.5px] text-[#64748B]">
                当前占用{" "}
                <span className="font-mono font-semibold text-[#1E293B]">
                  {cacheSizeMb.toFixed(1)} MB
                </span>
              </div>
            </div>
            <button
              type="button"
              disabled={clearingCache}
              onClick={() => void handleClearCache()}
              className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-[#F4F7FB] hover:bg-red-50 hover:text-red-600 disabled:opacity-60 border border-[#E2E8F0] text-[12.5px] font-medium text-[#334155]"
            >
              {clearingCache ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <Trash2 className="w-3.5 h-3.5" />
              )}
              一键清理
            </button>
          </div>
        </section>

        <section className="bg-white rounded-xl border border-[#E6EDF7] p-5 space-y-4">
          <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
            <Globe className="w-4 h-4 text-[#1A73F8]" />
            网络代理
          </div>

          <div>
            <label className="block text-[13px] font-semibold text-[#334155] mb-1.5">
              全局 HTTP 代理（用于插件市场拉取、安装包下载与 GitHub / Gitee 发布）
            </label>
            <input
              value={httpProxy}
              onChange={(e) => setHttpProxy(e.target.value)}
              placeholder="例如 http://127.0.0.1:7890"
              className="w-full px-3.5 py-2 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] font-mono text-[13px] text-[#334155] focus:outline-none focus:border-[#1A73F8]"
            />
          </div>
        </section>

        <section className="bg-white rounded-xl border border-[#E6EDF7] p-5 space-y-3.5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
              <Store className="w-4 h-4 text-[#1A73F8]" />
              插件市场上游地址配置
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={async () => {
                  try {
                    const spec = await apiBridge.readPluginMarketSpec();
                    await navigator.clipboard.writeText(spec.path);
                    setCopiedSpec(true);
                    showToast("已复制市场规范文档路径，可直接查看或喂给 Agent");
                    setTimeout(() => setCopiedSpec(false), 1800);
                  } catch (e) {
                    setErrorMsg(e instanceof Error ? e.message : String(e));
                  }
                }}
                className="px-2.5 py-1 rounded-lg bg-[#F5F3FF] hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[12px] font-medium inline-flex items-center gap-1"
              >
                {copiedSpec ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                <span>{copiedSpec ? "已复制规范路径" : "复制市场规范路径"}</span>
              </button>
              <button
                type="button"
                onClick={() => void apiBridge.openDocsDir()}
                className="px-2.5 py-1 rounded-lg bg-[#F4F7FB] hover:bg-[#E7EFFA] border border-[#E2E8F0] text-[#334155] text-[12px] font-medium inline-flex items-center gap-1"
              >
                <FolderOpen className="w-3.5 h-3.5" />
                <span>打开规范文档目录</span>
              </button>
            </div>
          </div>
          <p className="text-[12.5px] text-[#64748B] leading-relaxed">
            配置一个或多个上游插件市场索引（<code className="px-1 py-0.5 rounded bg-[#F1F5F9] font-mono text-[11.5px]">registry.json</code> 远程直链或本机绝对路径），支持对接独立开源 GitHub 插件仓库或自建私有插件市场。修改后点击右上角「保存设置」生效。
          </p>
          <div className="space-y-2.5">
            {marketSources.length === 0 ? (
              <div className="p-3.5 rounded-lg bg-[#FAFCFF] border border-dashed border-[#CBD5E1] text-[12.5px] text-[#64748B]">
                暂未配置上游市场地址，点击下方按钮添加你的插件仓库 registry.json 地址。
              </div>
            ) : (
              marketSources.map((src, idx) => (
                <div key={src.id || idx} className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                  <div className="flex items-center gap-2">
                    <input
                      value={src.name}
                      onChange={(e) =>
                        setMarketSources((prev) =>
                          prev.map((item, i) => (i === idx ? { ...item, name: e.target.value } : item))
                        )
                      }
                      placeholder="上游名称（如 官方插件市场 / 团队内部市场）"
                      className="flex-1 px-3 py-1.5 rounded-lg bg-white border border-[#DCE6F5] text-[12.5px] text-[#1E293B] focus:outline-none focus:border-[#1A73F8]"
                    />
                    <label className="inline-flex items-center gap-1.5 text-[12px] text-[#475569] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={src.enabled}
                        onChange={(e) =>
                          setMarketSources((prev) =>
                            prev.map((item, i) => (i === idx ? { ...item, enabled: e.target.checked } : item))
                          )
                        }
                      />
                      <span>启用</span>
                    </label>
                    <button
                      type="button"
                      onClick={() => setMarketSources((prev) => prev.filter((_, i) => i !== idx))}
                      className="p-1.5 rounded-lg hover:bg-red-50 text-[#94A3B8] hover:text-red-600"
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
                    placeholder="上游 registry.json 远程地址或本机绝对路径..."
                    className="w-full px-3 py-1.5 rounded-lg bg-white border border-[#DCE6F5] font-mono text-[12px] text-[#334155] focus:outline-none focus:border-[#1A73F8]"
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
              className="px-3 py-1.5 rounded-lg bg-[#F4F7FB] hover:bg-[#E7EFFA] border border-dashed border-[#94A3B8] text-[#334155] text-[12.5px] font-medium inline-flex items-center gap-1.5"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>新增上游市场地址</span>
            </button>
          </div>
        </section>

        <section className="bg-white rounded-xl border border-[#E6EDF7] p-5 space-y-4">
          <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
            <ShieldCheck className="w-4 h-4 text-[#1A73F8]" />
            窗口与生命周期
          </div>

          <div>
            <label className="block text-[13px] font-semibold text-[#334155] mb-1.5">
              点击关闭窗口时的行为
            </label>
            <select
              value={closeBehavior}
              onChange={(e) => setCloseBehavior(e.target.value)}
              className="w-full px-3.5 py-2 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[13px] text-[#334155]"
            >
              <option value="tray">最小化窗口以保持后台常驻插件运行（推荐）</option>
              <option value="quit_keep">直接退出应用</option>
            </select>
          </div>

          <div className="flex items-center justify-between pt-3 border-t border-[#F1F5F9]">
            <div>
              <div className="text-[13.5px] font-medium text-[#1E293B]">
                界面外观主题
              </div>
              <div className="text-[12.5px] text-[#64748B]">
                恢复宿主与所有插件的默认配色与圆角（可随时撤销主题插件的皮肤）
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
                showToast("已恢复默认外观主题");
              }}
              className="px-3.5 py-1.5 rounded-lg bg-[#F4F7FB] hover:bg-[#E7EFFA] border border-[#E2E8F0] text-[12.5px] font-medium text-[#334155]"
            >
              恢复默认外观
            </button>
          </div>
        </section>
      </div>

      {toast && (
        <div className="fixed bottom-9 right-6 z-50 px-4 py-2.5 rounded-xl bg-[#1E293B] text-white text-[13px] shadow-lg">
          {toast}
        </div>
      )}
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
    <div className="h-full flex flex-col">
      <div className="flex items-center gap-3.5 pb-5">
        <Info className="w-8 h-8 text-[#1A73F8] stroke-[2.1]" />
        <div>
          <h1 className="text-[22px] font-bold text-[#1E293B]">关于</h1>
          <p className="text-[13px] text-[#64748B] mt-0.5">
            版本信息、纯插件微内核架构与常用快捷键
          </p>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto pr-1 space-y-4 max-w-3xl">
        <div className="bg-white rounded-xl border border-[#E6EDF7] p-6 space-y-4">
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-center gap-4">
              <AppCubeLogo className="w-14 h-14" />
              <div>
                <h2 className="text-[20px] font-bold text-[#1E293B]">工具箱</h2>
                <p className="text-[13px] text-[#64748B] font-mono mt-0.5">
                  v{updateInfo?.currentVersion || "0.1.0"} · Pure Microkernel Plugin Host (Rust + Tauri v2)
                </p>
              </div>
            </div>

            <button
              type="button"
              disabled={checking}
              onClick={() => void handleCheckUpdate()}
              className="px-4 py-2 rounded-lg bg-[#EBF3FF] hover:bg-[#DCEBFF] disabled:opacity-60 text-[#1A73F8] text-[13px] font-semibold flex items-center gap-1.5"
            >
              {checking ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  检查中...
                </>
              ) : (
                "检查更新"
              )}
            </button>
          </div>

          {updateInfo && updateInfo.error && (
            <div className="px-3.5 py-2.5 rounded-lg bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12.5px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span className="break-all">检查更新失败：{updateInfo.error}</span>
            </div>
          )}

          {updateInfo && !updateInfo.error && !updateInfo.hasUpdate && (
            <div className="px-3.5 py-2.5 rounded-lg bg-[#ECFDF5] border border-[#A7F3D0] text-[#065F46] text-[12.5px] flex items-center justify-between gap-2">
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
                    className="h-7 px-3 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12px] font-medium inline-flex items-center gap-1"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    前往下载页
                  </a>
                )}
              </div>
              {updateInfo.releaseNotes && (
                <pre className="p-3 rounded-lg bg-white/80 border border-[#DBEAFE] text-[12px] text-[#334155] whitespace-pre-wrap font-sans leading-relaxed max-h-40 overflow-y-auto">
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
                      className="h-7 px-2.5 rounded-lg bg-white hover:bg-[#F8FAFF] border border-[#BFDBFE] text-[#1A73F8] text-[11.5px] font-medium inline-flex items-center gap-1"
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
        </div>

        <div className="bg-white rounded-xl border border-[#E6EDF7] p-6 space-y-3">
          <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
            <Cpu className="w-4 h-4 text-[#1A73F8]" />
            纯插件微内核架构
          </div>
          <p className="text-[13.5px] text-[#475569] leading-relaxed">
            主程序仅作为轻量级微内核宿主，提供插件发现、沙箱 UI 渲染、Rust/Python/Node.js 常驻进程通信、声明式配置页与跨插件联动总线。所有具体工具功能均以独立插件形式存放在应用数据目录的{" "}
            <code className="px-1.5 py-0.5 rounded bg-[#F1F5F9] font-mono text-[12px]">
              plugins/
            </code>{" "}
            文件夹中，可自由增删与扩展。
          </p>
        </div>

        <div className="bg-white rounded-xl border border-[#E6EDF7] p-6 space-y-3">
          <div className="flex items-center gap-2 text-[14.5px] font-bold text-[#1E293B]">
            <Keyboard className="w-4 h-4 text-[#1A73F8]" />
            常用快捷键
          </div>
          <div className="grid grid-cols-2 gap-3 text-[13px]">
            {[
              { key: "Ctrl + K", desc: "打开全局命令面板，快速切换插件" },
              { key: "Ctrl + ,", desc: "打开全局设置" },
            ].map((item) => (
              <div
                key={item.key}
                className="flex items-center justify-between px-3.5 py-2.5 rounded-lg bg-[#F8FAFC] border border-[#EDF2F7]"
              >
                <span className="text-[#475569]">{item.desc}</span>
                <kbd className="px-2 py-0.5 rounded bg-white border border-[#CBD5E1] font-mono text-[12px] text-[#1E293B]">
                  {item.key}
                </kbd>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};
