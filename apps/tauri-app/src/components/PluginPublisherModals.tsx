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
  GitBranch,
  KeyRound,
  Settings2,
} from "lucide-react";
import {
  PluginRecord,
  PublishTargetResult,
  PublisherConfig,
  PublisherTarget,
} from "../types/domain";
import { apiBridge } from "../services/bridge";
import { useToast } from "./Toast";
import { ConfirmModal } from "./ConfirmModal";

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
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [confirmDeleteTarget, setConfirmDeleteTarget] = useState<PublisherTarget | null>(null);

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
        branch: "main",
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

  const handleCopyUrl = (id: string, url: string) => {
    void navigator.clipboard.writeText(url);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 1500);
  };

  const enabledCount = targets.filter((t) => t.enabled).length;

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-3xl max-h-[88vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#FFF7ED] via-white to-[#F8FAFF] flex items-center justify-between gap-4 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#EA580C] to-[#F97316] text-white flex items-center justify-center shrink-0 shadow-sm">
              <Settings2 className="w-[18px] h-[18px]" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h3 className="text-[15.5px] font-bold text-[#0F172A]">
                  发布仓库配置
                </h3>
                <span className="px-2 py-0.5 rounded-full bg-[#FFF7ED] border border-[#FED7AA] text-[#C2410C] text-[10.5px] font-semibold">
                  已启用 {enabledCount} / {targets.length}
                </span>
              </div>
              <p className="text-[12px] text-[#64748B] mt-0.5">
                支持同时配置 GitHub 与 Gitee 实现一键双端发布，Token 仅加密/本地保存在应用数据目录
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭发布配置弹窗"
            className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto px-6 py-5 bg-[#F8FAFD] space-y-4">
          {error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12.5px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {loading ? (
            <div className="py-16 text-center space-y-2 text-[#64748B]">
              <RefreshCw className="w-5 h-5 animate-spin mx-auto text-[#F97316]" />
              <div className="text-[13px]">正在读取发布配置...</div>
            </div>
          ) : targets.length === 0 ? (
            <div className="py-14 text-center border border-dashed border-[#CBD5E1] rounded-2xl bg-white space-y-2">
              <div className="w-11 h-11 rounded-2xl bg-[#FFF7ED] text-[#EA580C] flex items-center justify-center mx-auto">
                <Rocket className="w-5 h-5" />
              </div>
              <div className="text-[14px] font-semibold text-[#1E293B]">
                尚未配置发布目标仓库
              </div>
              <div className="text-[12px] text-[#64748B]">
                添加 GitHub 或 Gitee 插件市场仓库后，即可在插件卡片上一键打包并发布
              </div>
            </div>
          ) : (
            targets.map((t) => {
              const isGitee = t.provider === "gitee";
              const revealed = Boolean(revealedIds[t.id]);
              const rawUrl = buildRawRegistryUrl(t);
              return (
                <div
                  key={t.id}
                  className={`rounded-2xl border bg-white shadow-[0_2px_10px_rgba(15,23,42,0.03)] overflow-hidden transition-all ${
                    t.enabled
                      ? isGitee
                        ? "border-[#FECACA]"
                        : "border-[#CBD5E1]"
                      : "border-[#E2E8F0] opacity-75"
                  }`}
                >
                  {/* Card Top Bar */}
                  <div
                    className={`px-4 py-2.5 border-b flex items-center gap-2.5 ${
                      isGitee
                        ? "bg-gradient-to-r from-[#FEF2F2] to-white border-[#FEE2E2]"
                        : "bg-gradient-to-r from-[#F1F5F9] to-white border-[#E2E8F0]"
                    }`}
                  >
                    <select
                      value={t.provider}
                      onChange={(e) =>
                        updateTarget(t.id, { provider: e.target.value })
                      }
                      className={`h-7 px-2.5 rounded-lg text-[11.5px] font-bold border-0 outline-none cursor-pointer ${
                        isGitee
                          ? "bg-[#C71D23] text-white"
                          : "bg-[#0F172A] text-white"
                      }`}
                    >
                      <option value="github">GitHub</option>
                      <option value="gitee">Gitee</option>
                    </select>

                    <input
                      type="text"
                      value={t.name}
                      onChange={(e) => updateTarget(t.id, { name: e.target.value })}
                      placeholder="目标显示名称"
                      className="flex-1 min-w-0 h-7 px-2.5 rounded-lg border border-transparent hover:border-[#CBD5E1] focus:border-[#1A73F8] focus:bg-white bg-transparent text-[13px] font-semibold text-[#0F172A] outline-none transition-colors"
                    />

                    <button
                      type="button"
                      onClick={() => updateTarget(t.id, { enabled: !t.enabled })}
                      className={`h-6 px-2.5 rounded-full text-[11px] font-semibold inline-flex items-center gap-1 transition-colors ${
                        t.enabled
                          ? "bg-[#ECFDF5] text-[#059669] border border-[#A7F3D0]"
                          : "bg-[#F1F5F9] text-[#64748B] border border-[#CBD5E1]"
                      }`}
                    >
                      <span
                        className={`w-1.5 h-1.5 rounded-full ${
                          t.enabled ? "bg-[#059669]" : "bg-[#94A3B8]"
                        }`}
                      />
                      {t.enabled ? "已启用" : "已停用"}
                    </button>

                    <button
                      type="button"
                      onClick={() => setConfirmDeleteTarget(t)}
                      title="删除此发布目标"
                      className="h-7 w-7 rounded-lg hover:bg-[#FEE2E2] text-[#94A3B8] hover:text-[#DC2626] inline-flex items-center justify-center transition-colors"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>

                  {/* Card Form Grid */}
                  <div className="p-4 space-y-3">
                    <div className="grid grid-cols-2 gap-3">
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-semibold text-[#64748B]">
                          Owner / 组织名
                        </span>
                        <input
                          type="text"
                          value={t.owner}
                          onChange={(e) => updateTarget(t.id, { owner: e.target.value })}
                          placeholder="例如 yourname"
                          className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12.5px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                      </label>
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-semibold text-[#64748B]">
                          仓库名称 (Repo)
                        </span>
                        <input
                          type="text"
                          value={t.repo}
                          onChange={(e) => updateTarget(t.id, { repo: e.target.value })}
                          placeholder="例如 DevTools-Plugins"
                          className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12.5px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                      </label>
                    </div>

                    <div className="grid grid-cols-3 gap-3">
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-semibold text-[#64748B] inline-flex items-center gap-1">
                          <GitBranch className="w-3 h-3" />
                          目标分支
                        </span>
                        <input
                          type="text"
                          value={t.branch}
                          onChange={(e) => updateTarget(t.id, { branch: e.target.value })}
                          placeholder="main"
                          className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                      </label>
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-semibold text-[#64748B]">
                          索引文件路径
                        </span>
                        <input
                          type="text"
                          value={t.registryPath}
                          onChange={(e) => updateTarget(t.id, { registryPath: e.target.value })}
                          placeholder="registry.json"
                          className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                      </label>
                      <label className="space-y-1 block">
                        <span className="text-[11px] font-semibold text-[#64748B]">
                          Release Tag 前缀
                        </span>
                        <input
                          type="text"
                          value={t.releaseTagPrefix}
                          onChange={(e) => updateTarget(t.id, { releaseTagPrefix: e.target.value })}
                          placeholder="v"
                          className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                      </label>
                    </div>

                    <label className="space-y-1 block">
                      <span className="text-[11px] font-semibold text-[#64748B] flex items-center justify-between">
                        <span className="inline-flex items-center gap-1">
                          <KeyRound className="w-3 h-3" />
                          访问令牌 (Token)
                        </span>
                        <span className="font-normal text-[#94A3B8]">
                          {isGitee ? "需勾选 projects 权限" : "需勾选 repo 权限"}
                        </span>
                      </span>
                      <div className="flex items-center gap-1.5">
                        <input
                          type={revealed ? "text" : "password"}
                          value={t.token}
                          onChange={(e) => updateTarget(t.id, { token: e.target.value })}
                          placeholder={
                            isGitee
                              ? "输入 Gitee 私人令牌..."
                              : "输入 GitHub Personal Access Token..."
                          }
                          className="flex-1 h-8 px-3 rounded-lg border border-[#DCE6F5] bg-[#FAFCFF] focus:bg-white focus:border-[#1A73F8] text-[12px] font-mono text-[#1E293B] outline-none transition-colors"
                        />
                        <button
                          type="button"
                          onClick={() =>
                            setRevealedIds((prev) => ({ ...prev, [t.id]: !prev[t.id] }))
                          }
                          className="h-8 w-8 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center transition-colors"
                        >
                          {revealed ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                        </button>
                      </div>
                    </label>

                    {rawUrl && (
                      <div className="px-3 py-2 rounded-xl bg-[#F4F7FC] border border-[#E5ECF6] flex items-center justify-between gap-2">
                        <span
                          className="text-[11px] font-mono text-[#475569] truncate flex-1"
                          title={rawUrl}
                        >
                          {rawUrl}
                        </span>
                        <div className="flex items-center gap-1.5 shrink-0">
                          <button
                            type="button"
                            onClick={() => handleCopyUrl(t.id, rawUrl)}
                            className="h-6 px-2 rounded-md bg-white hover:bg-[#EBF3FF] border border-[#DCE6F5] text-[#475569] hover:text-[#1A73F8] text-[11px] font-medium inline-flex items-center gap-1 transition-colors"
                          >
                            {copiedId === t.id ? (
                              <>
                                <Check className="w-3 h-3 text-[#059669]" />
                                <span className="text-[#059669]">已复制</span>
                              </>
                            ) : (
                              <>
                                <Copy className="w-3 h-3" />
                                <span>复制</span>
                              </>
                            )}
                          </button>
                          {onAddMarketSource && (
                            <button
                              type="button"
                              onClick={async () => {
                                await onAddMarketSource(t.name, rawUrl);
                                setAddedSourceId(t.id);
                                setTimeout(() => setAddedSourceId(null), 1800);
                              }}
                              className="h-6 px-2 rounded-md bg-[#EBF3FF] hover:bg-[#DBEAFE] text-[#1A73F8] text-[11px] font-medium inline-flex items-center gap-1 transition-colors"
                            >
                              {addedSourceId === t.id ? (
                                <>
                                  <Check className="w-3 h-3" />
                                  <span>已加入</span>
                                </>
                              ) : (
                                <>
                                  <Globe className="w-3 h-3" />
                                  <span>加入市场源</span>
                                </>
                              )}
                            </button>
                          )}
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Footer */}
        <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex flex-wrap items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => addTarget("github")}
              className="h-8 px-3 rounded-lg bg-[#0F172A] hover:bg-[#1E293B] text-white text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>添加 GitHub</span>
            </button>
            <button
              type="button"
              onClick={() => addTarget("gitee")}
              className="h-8 px-3 rounded-lg bg-[#C71D23] hover:bg-[#A8181D] text-white text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>添加 Gitee</span>
            </button>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="h-8 px-4 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[12.5px] font-medium text-[#475569] transition-colors"
            >
              取消
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={() => void handleSave()}
              className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12.5px] font-semibold inline-flex items-center gap-1.5 shadow-[0_2px_8px_rgba(26,115,248,0.25)] disabled:opacity-60 transition-colors"
            >
              <Save className="w-3.5 h-3.5" />
              <span>{saving ? "保存中..." : "保存配置"}</span>
            </button>
          </div>
        </div>
      </div>

      <ConfirmModal
        open={Boolean(confirmDeleteTarget)}
        title="确认删除发布目标"
        description={`确定要删除发布目标「${confirmDeleteTarget?.name || confirmDeleteTarget?.provider || ""}」吗？删除后需点击「保存配置」才会永久生效。`}
        detail={
          confirmDeleteTarget
            ? `${confirmDeleteTarget.provider}: ${confirmDeleteTarget.owner || "(未填)"}/${confirmDeleteTarget.repo || "(未填)"}`
            : undefined
        }
        confirmText="确认删除"
        onCancel={() => setConfirmDeleteTarget(null)}
        onConfirm={() => {
          if (confirmDeleteTarget) {
            removeTarget(confirmDeleteTarget.id);
          }
          setConfirmDeleteTarget(null);
        }}
      />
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

const OS_OPTIONS: Array<{ key: "windows" | "macos" | "linux"; label: string }> = [
  { key: "windows", label: "Windows" },
  { key: "macos", label: "macOS" },
  { key: "linux", label: "Linux" },
];

export const PublishPluginModal: React.FC<PublishPluginModalProps> = ({
  plugin,
  targets,
  onClose,
  onOpenConfig,
  onAddMarketSource,
}) => {
  const toast = useToast();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [selectedPlatforms, setSelectedPlatforms] = useState<
    Array<"windows" | "macos" | "linux">
  >(["windows"]);
  const [changelog, setChangelog] = useState("");
  const [publishing, setPublishing] = useState(false);
  const [results, setResults] = useState<PublishTargetResult[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copiedUrl, setCopiedUrl] = useState<string | null>(null);

  useEffect(() => {
    if (!plugin) return;
    setSelectedIds(targets.filter((t) => t.enabled).map((t) => t.id));
    setChangelog(`发布 ${plugin.name} v${plugin.version}`);
    const rawPlats = (plugin.platforms || []).map((p) => p.toLowerCase());
    if (rawPlats.includes("*") || rawPlats.length === 0) {
      setSelectedPlatforms(["windows", "macos", "linux"]);
    } else {
      const mapped = rawPlats.filter(
        (p): p is "windows" | "macos" | "linux" =>
          p === "windows" || p === "macos" || p === "linux"
      );
      setSelectedPlatforms(mapped.length > 0 ? mapped : ["windows"]);
    }
    setResults(null);
    setError(null);
  }, [plugin, targets]);

  if (!plugin) return null;

  const toggleId = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const togglePlatform = (key: "windows" | "macos" | "linux") => {
    setSelectedPlatforms((prev) => {
      if (prev.includes(key)) {
        return prev.length > 1 ? prev.filter((x) => x !== key) : prev;
      }
      return [...prev, key];
    });
  };

  const handlePublish = async () => {
    if (selectedIds.length === 0) {
      setError("请至少选择一个发布目标");
      return;
    }
    if (selectedPlatforms.length === 0) {
      setError("请至少选择一个支持平台");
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
        universalPlatform: selectedPlatforms.length === 3,
        platforms: selectedPlatforms,
      });
      setResults(res);
      const okCount = res.filter((r) => r.ok).length;
      if (okCount === res.length) {
        toast.success(`「${plugin.name}」v${plugin.version} 已全部发布成功（${okCount}/${res.length}）`);
      } else if (okCount > 0) {
        toast.warning(`部分成功：${okCount}/${res.length} 个市场源发布完成`);
      } else {
        toast.error(`发布失败：所有目标均未能完成`);
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      toast.error(msg);
    } finally {
      setPublishing(false);
    }
  };

  const handleCopy = (text: string, label = "已复制到剪贴板") => {
    void navigator.clipboard.writeText(text);
    setCopiedUrl(text);
    toast.success(label);
    setTimeout(() => setCopiedUrl(null), 1500);
  };

  const okCount = results ? results.filter((r) => r.ok).length : 0;
  const totalCount = results ? results.length : 0;

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-xl max-h-[88vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] flex flex-col overflow-hidden">
        <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#EBF3FF] via-white to-[#F8FAFF] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <div className={`w-9 h-9 rounded-xl text-white flex items-center justify-center shrink-0 shadow-sm ${
              results
                ? okCount === totalCount
                  ? "bg-gradient-to-br from-[#059669] to-[#10B981]"
                  : "bg-gradient-to-br from-[#D97706] to-[#F59E0B]"
                : "bg-gradient-to-br from-[#1A73F8] to-[#3B82F6]"
            }`}>
              {results ? (
                <CheckCircle2 className="w-[18px] h-[18px]" />
              ) : (
                <Rocket className="w-4 h-4" />
              )}
            </div>
            <div className="min-w-0">
              <h3 className="text-[15px] font-bold text-[#0F172A] truncate">
                {results ? `发布结果：${plugin.name}` : `发布到市场：${plugin.name}`}
              </h3>
              <p className="text-[11.5px] text-[#64748B] mt-0.5 font-mono truncate">
                {plugin.id} · v{plugin.version}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭发布弹窗"
            className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-6 space-y-4 overflow-y-auto bg-[#F8FAFD] flex-1 min-h-0">
          {error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span className="break-all">{error}</span>
            </div>
          )}

          {results ? (
            /* ---- Focused Results View ---- */
            <div className="space-y-3">
              <div
                className={`px-4 py-3 rounded-xl border flex items-center justify-between gap-3 ${
                  okCount === totalCount
                    ? "bg-[#ECFDF5] border-[#A7F3D0] text-[#065F46]"
                    : okCount > 0
                    ? "bg-[#FFFBEB] border-[#FDE68A] text-[#92400E]"
                    : "bg-[#FEF2F2] border-[#FECACA] text-[#991B1B]"
                }`}
              >
                <div className="text-[13px] font-bold">
                  {okCount === totalCount
                    ? "全部市场源发布成功"
                    : okCount > 0
                    ? "部分市场源发布成功"
                    : "发布失败"}
                </div>
                <span className="px-2.5 py-0.5 rounded-full bg-white/80 text-[11.5px] font-mono font-semibold">
                  {okCount} / {totalCount}
                </span>
              </div>

              {results.map((r) => (
                <div
                  key={r.targetId}
                  className={`p-4 rounded-2xl border bg-white shadow-[0_2px_8px_rgba(15,23,42,0.03)] space-y-2.5 ${
                    r.ok ? "border-[#A7F3D0]" : "border-[#FECACA]"
                  }`}
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      {r.ok ? (
                        <CheckCircle2 className="w-4 h-4 text-[#059669] shrink-0" />
                      ) : (
                        <AlertCircle className="w-4 h-4 text-[#DC2626] shrink-0" />
                      )}
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-bold uppercase shrink-0 ${
                          r.provider === "gitee"
                            ? "bg-[#C71D23] text-white"
                            : "bg-[#0F172A] text-white"
                        }`}
                      >
                        {r.provider}
                      </span>
                      <span className="text-[13px] font-semibold text-[#0F172A] truncate">
                        {r.targetName}
                      </span>
                    </div>
                    <span
                      className={`text-[11px] font-semibold shrink-0 ${
                        r.ok ? "text-[#059669]" : "text-[#DC2626]"
                      }`}
                    >
                      {r.ok ? "成功" : "失败"}
                    </span>
                  </div>

                  <div className="text-[12px] text-[#475569] break-all">{r.message}</div>

                  {r.sha256 && (
                    <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-[#F8FAFC] border border-[#EDF2FA] text-[11px] font-mono text-[#64748B]">
                      <span className="truncate" title={r.sha256}>
                        SHA-256: {r.sha256.slice(0, 20)}...{r.sha256.slice(-10)}
                      </span>
                      <button
                        type="button"
                        onClick={() => handleCopy(r.sha256!, "已复制完整 SHA-256")}
                        className="text-[#1A73F8] hover:underline shrink-0 font-sans font-medium"
                      >
                        复制摘要
                      </button>
                    </div>
                  )}

                  {r.ok && r.registryRawUrl && (
                    <div className="flex flex-wrap items-center gap-2 pt-0.5">
                      <button
                        type="button"
                        onClick={() => handleCopy(r.registryRawUrl!, "已复制 registry.json 地址")}
                        className="h-7 px-2.5 rounded-lg bg-[#F4F7FC] hover:bg-[#EBF3FF] border border-[#DCE6F5] text-[#334155] hover:text-[#1A73F8] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
                      >
                        {copiedUrl === r.registryRawUrl ? (
                          <Check className="w-3 h-3 text-[#059669]" />
                        ) : (
                          <Copy className="w-3 h-3" />
                        )}
                        复制索引地址
                      </button>
                      {onAddMarketSource && (
                        <button
                          type="button"
                          onClick={async () => {
                            await onAddMarketSource(r.targetName, r.registryRawUrl!);
                            toast.success(`已将「${r.targetName}」加入本机市场源`);
                          }}
                          className="h-7 px-2.5 rounded-lg bg-[#EBF3FF] hover:bg-[#DBEAFE] text-[#1A73F8] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
                        >
                          <Globe className="w-3 h-3" />
                          加入市场源
                        </button>
                      )}
                      {r.releaseUrl && (
                        <a
                          href={r.releaseUrl}
                          target="_blank"
                          rel="noreferrer"
                          className="h-7 px-2.5 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#334155] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
                        >
                          <ExternalLink className="w-3 h-3" />
                          查看 Release
                        </a>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          ) : (
            /* ---- Form View ---- */
            <>
              {targets.length === 0 ? (
                <div className="p-5 rounded-2xl border border-dashed border-[#CBD5E1] bg-white text-center space-y-2.5">
                  <div className="text-[13px] font-medium text-[#334155]">
                    还没有配置 GitHub 或 Gitee 发布仓库
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      onClose();
                      onOpenConfig();
                    }}
                    className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12px] font-semibold"
                  >
                    前往发布配置
                  </button>
                </div>
              ) : (
                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[12px] font-semibold text-[#334155]">
                      发布目标（支持双端同时发布）
                    </span>
                    <span className="text-[11px] text-[#94A3B8]">
                      已选 {selectedIds.length} / {targets.length}
                    </span>
                  </div>
                  <div className="space-y-2">
                    {targets.map((t) => {
                      const checked = selectedIds.includes(t.id);
                      const isGitee = t.provider === "gitee";
                      return (
                        <label
                          key={t.id}
                          className={`flex items-start gap-2.5 px-3.5 py-2.5 rounded-xl border bg-white cursor-pointer transition-all ${
                            checked
                              ? "border-[#1A73F8] ring-2 ring-[#1A73F8]/10"
                              : "border-[#DCE6F5] hover:border-[#93C5FD]"
                          }`}
                        >
                          <input
                            type="checkbox"
                            checked={checked}
                            onChange={() => toggleId(t.id)}
                            className="accent-[#1A73F8] mt-1 shrink-0"
                          />
                          <div className="min-w-0 flex-1 space-y-0.5">
                            <div className="flex items-center gap-2 min-w-0">
                              <span
                                className={`px-1.5 py-0.5 rounded text-[10px] font-bold uppercase shrink-0 ${
                                  isGitee
                                    ? "bg-[#C71D23] text-white"
                                    : "bg-[#0F172A] text-white"
                                }`}
                              >
                                {t.provider}
                              </span>
                              <span className="text-[12.5px] font-semibold text-[#0F172A] truncate">
                                {t.name}
                              </span>
                            </div>
                            <div className="text-[11px] font-mono text-[#64748B] truncate">
                              {t.owner}/{t.repo}@{t.branch}
                            </div>
                          </div>
                        </label>
                      );
                    })}
                  </div>
                </div>
              )}

              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-[12px] font-semibold text-[#334155]">
                    支持平台
                  </span>
                  <span className="text-[11px] text-[#94A3B8]">
                    {selectedPlatforms.length === 3
                      ? "全部三平台"
                      : `已选 ${selectedPlatforms.length} 个平台`}
                  </span>
                </div>
                <div className="grid grid-cols-3 gap-2">
                  {OS_OPTIONS.map((opt) => {
                    const active = selectedPlatforms.includes(opt.key);
                    return (
                      <button
                        key={opt.key}
                        type="button"
                        onClick={() => togglePlatform(opt.key)}
                        className={`h-9 rounded-xl border text-[12.5px] font-semibold inline-flex items-center justify-center gap-1.5 transition-all ${
                          active
                            ? "bg-[#EBF3FF] border-[#1A73F8] text-[#1A73F8] shadow-[0_1px_4px_rgba(26,115,248,0.12)]"
                            : "bg-white border-[#DCE6F5] text-[#64748B] hover:border-[#93C5FD]"
                        }`}
                      >
                        {active && <Check className="w-3.5 h-3.5" />}
                        <span>{opt.label}</span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="text-[12px] font-semibold text-[#334155]">
                  更新日志 (changelog)
                </div>
                <textarea
                  rows={3}
                  value={changelog}
                  onChange={(e) => setChangelog(e.target.value)}
                  placeholder="描述本版本新增功能或修复内容..."
                  className="w-full p-3 rounded-xl border border-[#DCE6F5] bg-white text-[12.5px] outline-none focus:border-[#1A73F8] transition-colors"
                />
              </div>
            </>
          )}
        </div>

        <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex items-center justify-end gap-2 shrink-0">
          {results ? (
            <>
              <button
                type="button"
                onClick={() => setResults(null)}
                className="h-8 px-4 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[12.5px] font-medium text-[#475569] transition-colors"
              >
                返回修改
              </button>
              <button
                type="button"
                onClick={onClose}
                className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12.5px] font-semibold transition-colors"
              >
                完成
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                onClick={onClose}
                className="h-8 px-4 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[12.5px] font-medium text-[#475569] transition-colors"
              >
                关闭
              </button>
              <button
                type="button"
                disabled={
                  publishing ||
                  targets.length === 0 ||
                  selectedIds.length === 0 ||
                  selectedPlatforms.length === 0
                }
                onClick={() => void handlePublish()}
                className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12.5px] font-semibold inline-flex items-center gap-1.5 shadow-[0_2px_8px_rgba(26,115,248,0.25)] disabled:opacity-50 transition-colors"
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
            </>
          )}
        </div>
      </div>
    </div>
  );
};
