import React, { useEffect, useState } from "react";
import {
  X,
  Plus,
  Trash2,
  Save,
  Eye,
  EyeOff,
  Rocket,
  CheckCircle2,
  AlertCircle,
  ExternalLink,
  Copy,
  Check,
  Globe,
  RefreshCw,
} from "lucide-react";
import {
  PluginRecord,
  PublishTargetResult,
  PublisherConfig,
  PublisherTarget,
} from "../types/domain";
import { apiBridge } from "../services/bridge";

interface PublisherConfigModalProps {
  open: boolean;
  onClose: () => void;
  onSaved: (config: PublisherConfig) => void;
  onAddMarketSource?: (name: string, rawUrl: string) => Promise<void>;
}

function buildRawRegistryUrl(target: PublisherTarget): string {
  const path = (target.registryPath || "registry.json").trim().replace(/^\/+/, "") || "registry.json";
  const branch = (target.branch || "main").trim() || "main";
  const owner = target.owner.trim();
  const repo = target.repo.trim();
  if (!owner || !repo) return "";
  if (target.provider === "gitee") {
    return `https://gitee.com/${owner}/${repo}/raw/${branch}/${path}`;
  }
  return `https://raw.githubusercontent.com/${owner}/${repo}/${branch}/${path}`;
}

export const PublisherConfigModal: React.FC<PublisherConfigModalProps> = ({
  open,
  onClose,
  onSaved,
  onAddMarketSource,
}) => {
  const [targets, setTargets] = useState<PublisherTarget[]>([]);
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [revealedIds, setRevealedIds] = useState<Record<string, boolean>>({});
  const [addedSourceId, setAddedSourceId] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setLoading(true);
    apiBridge
      .getPublisherConfig()
      .then((cfg) => {
        setTargets(cfg.targets || []);
      })
      .catch((e) => setError(e instanceof Error ? e.message : String(e)))
      .finally(() => setLoading(false));
  }, [open]);

  if (!open) return null;

  const addTarget = (provider: "github" | "gitee") => {
    const id = `${provider}-${Date.now()}`;
    setTargets((prev) => [
      ...prev,
      {
        id,
        name: provider === "gitee" ? "Gitee 插件仓库" : "GitHub 插件仓库",
        provider,
        owner: "",
        repo: "",
        branch: provider === "gitee" ? "master" : "main",
        token: "",
        releaseTagPrefix: "v",
        registryPath: "registry.json",
        enabled: true,
      },
    ]);
  };

  const updateTarget = (id: string, patch: Partial<PublisherTarget>) => {
    setTargets((prev) => prev.map((t) => (t.id === id ? { ...t, ...patch } : t)));
  };

  const removeTarget = (id: string) => {
    setTargets((prev) => prev.filter((t) => t.id !== id));
  };

  const handleSave = async () => {
    setError(null);
    setSaving(true);
    try {
      const saved = await apiBridge.savePublisherConfig({ targets });
      setTargets(saved.targets || []);
      onSaved(saved);
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/35 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="w-full max-w-2xl max-h-[85vh] bg-white rounded-2xl border border-[#E2E8F0] shadow-2xl flex flex-col overflow-hidden">
        <div className="px-5 py-3.5 border-b border-[#EEF2F7] flex items-center justify-between">
          <div>
            <h3 className="text-[14.5px] font-semibold text-[#0F172A]">
              发布仓库配置（GitHub / Gitee）
            </h3>
            <p className="text-[11.5px] text-[#64748B] mt-0.5">
              Token 仅保存在本机应用数据目录，不会提交至任何 Git 仓库。可同时配置双端实现镜像发布。
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="h-7 w-7 rounded-lg hover:bg-[#F1F5F9] text-[#64748B] inline-flex items-center justify-center"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-3">
          {error && (
            <div className="px-3 py-2 rounded-lg bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {loading ? (
            <div className="py-10 text-center text-[12.5px] text-[#64748B]">
              正在加载配置...
            </div>
          ) : targets.length === 0 ? (
            <div className="py-10 text-center border border-dashed border-[#CBD5E1] rounded-xl bg-[#F8FAFC]">
              <div className="text-[13px] font-medium text-[#334155]">
                尚未配置发布目标仓库
              </div>
              <div className="text-[11.5px] text-[#64748B] mt-1">
                点击下方按钮添加 GitHub 或 Gitee 插件市场仓库
              </div>
            </div>
          ) : (
            targets.map((t) => {
              const revealed = Boolean(revealedIds[t.id]);
              const rawUrl = buildRawRegistryUrl(t);
              return (
                <div
                  key={t.id}
                  className="p-3.5 rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] space-y-2.5"
                >
                  <div className="flex items-center gap-2">
                    <select
                      value={t.provider}
                      onChange={(e) =>
                        updateTarget(t.id, {
                          provider: e.target.value,
                        })
                      }
                      className="h-7 px-2 rounded-lg border border-[#CBD5E1] bg-white text-[12px] font-medium text-[#0F172A]"
                    >
                      <option value="github">GitHub</option>
                      <option value="gitee">Gitee</option>
                    </select>
                    <input
                      type="text"
                      value={t.name}
                      onChange={(e) => updateTarget(t.id, { name: e.target.value })}
                      placeholder="目标显示名称"
                      className="flex-1 h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                    <label className="inline-flex items-center gap-1 text-[11.5px] text-[#475569] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={t.enabled}
                        onChange={(e) => updateTarget(t.id, { enabled: e.target.checked })}
                      />
                      启用
                    </label>
                    <button
                      type="button"
                      onClick={() => removeTarget(t.id)}
                      className="h-7 w-7 rounded-lg hover:bg-[#FEF2F2] text-[#94A3B8] hover:text-[#DC2626] inline-flex items-center justify-center"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>

                  <div className="grid grid-cols-2 gap-2">
                    <input
                      type="text"
                      value={t.owner}
                      onChange={(e) => updateTarget(t.id, { owner: e.target.value })}
                      placeholder="Owner / 组织名（如 yourname）"
                      className="h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                    <input
                      type="text"
                      value={t.repo}
                      onChange={(e) => updateTarget(t.id, { repo: e.target.value })}
                      placeholder="仓库名（如 devtools-plugins）"
                      className="h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                  </div>

                  <div className="grid grid-cols-3 gap-2">
                    <input
                      type="text"
                      value={t.branch}
                      onChange={(e) => updateTarget(t.id, { branch: e.target.value })}
                      placeholder="分支 (main)"
                      className="h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                    <input
                      type="text"
                      value={t.registryPath}
                      onChange={(e) => updateTarget(t.id, { registryPath: e.target.value })}
                      placeholder="registry.json"
                      className="h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                    <input
                      type="text"
                      value={t.releaseTagPrefix}
                      onChange={(e) => updateTarget(t.id, { releaseTagPrefix: e.target.value })}
                      placeholder="Tag 前缀 (v)"
                      className="h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px]"
                    />
                  </div>

                  <div className="flex items-center gap-1.5">
                    <input
                      type={revealed ? "text" : "password"}
                      value={t.token}
                      onChange={(e) => updateTarget(t.id, { token: e.target.value })}
                      placeholder={
                        t.provider === "gitee"
                          ? "Gitee 私人令牌 (projects 权限)"
                          : "GitHub Personal Access Token (repo 权限)"
                      }
                      className="flex-1 h-7 px-2.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px] font-mono"
                    />
                    <button
                      type="button"
                      onClick={() =>
                        setRevealedIds((prev) => ({ ...prev, [t.id]: !prev[t.id] }))
                      }
                      className="h-7 w-7 rounded-lg border border-[#CBD5E1] bg-white text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center"
                    >
                      {revealed ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                    </button>
                  </div>

                  {rawUrl && (
                    <div className="flex items-center justify-between gap-2 text-[11px] text-[#64748B] pt-0.5">
                      <span className="truncate font-mono">{rawUrl}</span>
                      {onAddMarketSource && (
                        <button
                          type="button"
                          onClick={async () => {
                            await onAddMarketSource(t.name, rawUrl);
                            setAddedSourceId(t.id);
                            setTimeout(() => setAddedSourceId(null), 1800);
                          }}
                          className="shrink-0 h-5 px-2 rounded bg-[#EBF3FF] hover:bg-[#DBEAFE] text-[#1A73F8] font-medium inline-flex items-center gap-1"
                        >
                          {addedSourceId === t.id ? (
                            <>
                              <Check className="w-3 h-3" />
                              已加入市场源
                            </>
                          ) : (
                            <>
                              <Globe className="w-3 h-3" />
                              加入市场源
                            </>
                          )}
                        </button>
                      )}
                    </div>
                  )}
                </div>
              );
            })
          )}

          <div className="flex items-center gap-2 pt-1">
            <button
              type="button"
              onClick={() => addTarget("github")}
              className="h-7 px-3 rounded-lg bg-[#0F172A] hover:bg-[#1E293B] text-white text-[11.5px] font-medium inline-flex items-center gap-1"
            >
              <Plus className="w-3.5 h-3.5" />
              添加 GitHub 仓库
            </button>
            <button
              type="button"
              onClick={() => addTarget("gitee")}
              className="h-7 px-3 rounded-lg bg-[#C71D23] hover:bg-[#A8181D] text-white text-[11.5px] font-medium inline-flex items-center gap-1"
            >
              <Plus className="w-3.5 h-3.5" />
              添加 Gitee 仓库
            </button>
          </div>
        </div>

        <div className="px-5 py-3 border-t border-[#EEF2F7] flex items-center justify-end gap-2 bg-[#F8FAFC]">
          <button
            type="button"
            onClick={onClose}
            className="h-8 px-3.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px] text-[#475569] hover:bg-[#F1F5F9]"
          >
            取消
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={() => void handleSave()}
            className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12px] font-medium inline-flex items-center gap-1.5 disabled:opacity-60"
          >
            <Save className="w-3.5 h-3.5" />
            <span>{saving ? "保存中..." : "保存配置"}</span>
          </button>
        </div>
      </div>
    </div>
  );
};

interface PublishPluginModalProps {
  plugin: PluginRecord | null;
  targets: PublisherTarget[];
  onClose: () => void;
  onOpenConfig: () => void;
  onAddMarketSource?: (name: string, rawUrl: string) => Promise<void>;
}

export const PublishPluginModal: React.FC<PublishPluginModalProps> = ({
  plugin,
  targets,
  onClose,
  onOpenConfig,
  onAddMarketSource,
}) => {
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [changelog, setChangelog] = useState("");
  const [universalPlatform, setUniversalPlatform] = useState(false);
  const [publishing, setPublishing] = useState(false);
  const [results, setResults] = useState<PublishTargetResult[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copiedUrl, setCopiedUrl] = useState<string | null>(null);

  useEffect(() => {
    if (!plugin) return;
    setSelectedIds(targets.filter((t) => t.enabled).map((t) => t.id));
    setChangelog(`发布 ${plugin.name} v${plugin.version}`);
    setUniversalPlatform(plugin.distribution === "ui_only" || plugin.kind === "ui_tool");
    setResults(null);
    setError(null);
  }, [plugin, targets]);

  if (!plugin) return null;

  const toggleId = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handlePublish = async () => {
    if (selectedIds.length === 0) {
      setError("请至少选择一个发布目标");
      return;
    }
    setError(null);
    setResults(null);
    setPublishing(true);
    try {
      const res = await apiBridge.publishPlugin({
        pluginId: plugin.id,
        targetIds: selectedIds,
        changelog,
        createRelease: true,
        universalPlatform,
      });
      setResults(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setPublishing(false);
    }
  };

  const handleCopy = (text: string) => {
    void navigator.clipboard.writeText(text);
    setCopiedUrl(text);
    setTimeout(() => setCopiedUrl(null), 1500);
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/35 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="w-full max-w-xl bg-white rounded-2xl border border-[#E2E8F0] shadow-2xl flex flex-col overflow-hidden">
        <div className="px-5 py-3.5 border-b border-[#EEF2F7] flex items-center justify-between">
          <div>
            <h3 className="text-[14.5px] font-semibold text-[#0F172A] flex items-center gap-2">
              <Rocket className="w-4 h-4 text-[#1A73F8]" />
              <span>发布插件到市场：{plugin.name}</span>
            </h3>
            <p className="text-[11.5px] text-[#64748B] mt-0.5 font-mono">
              {plugin.id} · v{plugin.version}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="h-7 w-7 rounded-lg hover:bg-[#F1F5F9] text-[#64748B] inline-flex items-center justify-center"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-3.5 max-h-[70vh] overflow-y-auto">
          {error && (
            <div className="px-3 py-2 rounded-lg bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {targets.length === 0 ? (
            <div className="p-4 rounded-xl border border-dashed border-[#CBD5E1] bg-[#F8FAFC] text-center space-y-2">
              <div className="text-[12.5px] text-[#334155]">
                还没有配置 GitHub 或 Gitee 发布仓库
              </div>
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onOpenConfig();
                }}
                className="h-7 px-3 rounded-lg bg-[#1A73F8] text-white text-[12px] font-medium"
              >
                前往发布配置
              </button>
            </div>
          ) : (
            <div className="space-y-1.5">
              <div className="text-[12px] font-medium text-[#334155]">
                选择发布目标（支持 GitHub 与 Gitee 同时发布）
              </div>
              <div className="space-y-1.5">
                {targets.map((t) => (
                  <label
                    key={t.id}
                    className="flex items-center justify-between px-3 py-2 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] cursor-pointer hover:border-[#93C5FD]"
                  >
                    <div className="flex items-center gap-2">
                      <input
                        type="checkbox"
                        checked={selectedIds.includes(t.id)}
                        onChange={() => toggleId(t.id)}
                      />
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-semibold uppercase ${
                          t.provider === "gitee"
                            ? "bg-[#FEE2E2] text-[#B91C1C]"
                            : "bg-[#E2E8F0] text-[#0F172A]"
                        }`}
                      >
                        {t.provider}
                      </span>
                      <span className="text-[12.5px] font-medium text-[#0F172A]">
                        {t.name}
                      </span>
                    </div>
                    <span className="text-[11px] font-mono text-[#64748B]">
                      {t.owner}/{t.repo}@{t.branch}
                    </span>
                  </label>
                ))}
              </div>
            </div>
          )}

          <div className="space-y-1">
            <div className="text-[12px] font-medium text-[#334155]">更新日志 (changelog)</div>
            <textarea
              rows={3}
              value={changelog}
              onChange={(e) => setChangelog(e.target.value)}
              placeholder="描述本版本新增功能或修复内容..."
              className="w-full p-2.5 rounded-lg border border-[#CBD5E1] text-[12px] outline-none focus:border-[#1A73F8]"
            />
          </div>

          <label className="flex items-center gap-2 text-[12px] text-[#475569] cursor-pointer">
            <input
              type="checkbox"
              checked={universalPlatform}
              onChange={(e) => setUniversalPlatform(e.target.checked)}
            />
            标记为全平台通用包（在 registry.json 中写入平台键 `*`）
          </label>

          {results && (
            <div className="space-y-2 pt-1">
              <div className="text-[12px] font-semibold text-[#0F172A]">发布结果</div>
              {results.map((r) => (
                <div
                  key={r.targetId}
                  className={`p-3 rounded-xl border text-[12px] space-y-1 ${
                    r.ok
                      ? "bg-[#ECFDF5] border-[#A7F3D0] text-[#065F46]"
                      : "bg-[#FEF2F2] border-[#FECACA] text-[#991B1B]"
                  }`}
                >
                  <div className="flex items-center gap-1.5 font-semibold">
                    {r.ok ? (
                      <CheckCircle2 className="w-4 h-4 shrink-0" />
                    ) : (
                      <AlertCircle className="w-4 h-4 shrink-0" />
                    )}
                    <span>
                      {r.targetName} ({r.provider})
                    </span>
                  </div>
                  <div className="text-[11.5px] break-all">{r.message}</div>
                  {r.sha256 && (
                    <div className="text-[10.5px] font-mono opacity-80 break-all">
                      SHA-256: {r.sha256}
                    </div>
                  )}
                  {r.ok && r.registryRawUrl && (
                    <div className="flex flex-wrap items-center gap-2 pt-1">
                      <button
                        type="button"
                        onClick={() => handleCopy(r.registryRawUrl!)}
                        className="h-6 px-2 rounded bg-white/80 hover:bg-white border border-current/20 text-[11px] inline-flex items-center gap-1"
                      >
                        {copiedUrl === r.registryRawUrl ? (
                          <Check className="w-3 h-3" />
                        ) : (
                          <Copy className="w-3 h-3" />
                        )}
                        复制 registry.json 地址
                      </button>
                      {onAddMarketSource && (
                        <button
                          type="button"
                          onClick={() => void onAddMarketSource(r.targetName, r.registryRawUrl!)}
                          className="h-6 px-2 rounded bg-white/80 hover:bg-white border border-current/20 text-[11px] inline-flex items-center gap-1"
                        >
                          <Globe className="w-3 h-3" />
                          加入本机市场源
                        </button>
                      )}
                      {r.releaseUrl && (
                        <a
                          href={r.releaseUrl}
                          target="_blank"
                          rel="noreferrer"
                          className="h-6 px-2 rounded bg-white/80 hover:bg-white border border-current/20 text-[11px] inline-flex items-center gap-1"
                        >
                          <ExternalLink className="w-3 h-3" />
                          打开 Release
                        </a>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="px-5 py-3 border-t border-[#EEF2F7] flex items-center justify-end gap-2 bg-[#F8FAFC]">
          <button
            type="button"
            onClick={onClose}
            className="h-8 px-3.5 rounded-lg border border-[#CBD5E1] bg-white text-[12px] text-[#475569] hover:bg-[#F1F5F9]"
          >
            关闭
          </button>
          <button
            type="button"
            disabled={publishing || targets.length === 0 || selectedIds.length === 0}
            onClick={() => void handlePublish()}
            className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12px] font-medium inline-flex items-center gap-1.5 disabled:opacity-50"
          >
            {publishing ? (
              <>
                <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                <span>打包并发布中...</span>
              </>
            ) : (
              <>
                <Rocket className="w-3.5 h-3.5" />
                <span>一键打包并发布</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};
