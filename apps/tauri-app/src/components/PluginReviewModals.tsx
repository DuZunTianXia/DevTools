import React, { useEffect, useState } from "react";
import {
  X,
  Send,
  ClipboardCheck,
  RefreshCw,
  Download,
  CheckCircle2,
  XCircle,
  AlertCircle,
  ExternalLink,
  Copy,
  Check,
  FolderOpen,
  ShieldCheck,
  Package,
  Rocket,
  KeyRound,
} from "lucide-react";
import {
  PluginRecord,
  PluginSubmissionItem,
  PublishTargetResult,
  PublisherTarget,
  ReviewDownloadResult,
  SubmissionSubmitResult,
} from "../types/domain";
import { apiBridge } from "../services/bridge";

interface SubmitPluginModalProps {
  plugin: PluginRecord | null;
  targets: PublisherTarget[];
  onClose: () => void;
}

const PRESET_MARKETS = [
  {
    key: "gitee-official",
    label: "Gitee 官方市场",
    provider: "gitee" as const,
    owner: "XiaoLangGittee",
    repo: "DevTools-Plugins",
  },
  {
    key: "github-official",
    label: "GitHub 官方市场",
    provider: "github" as const,
    owner: "DuZunTianXia",
    repo: "DevTools-Plugins",
  },
];

export const SubmitPluginModal: React.FC<SubmitPluginModalProps> = ({
  plugin,
  targets,
  onClose,
}) => {
  const [provider, setProvider] = useState<"github" | "gitee">("gitee");
  const [owner, setOwner] = useState("XiaoLangGittee");
  const [repo, setRepo] = useState("DevTools-Plugins");
  const [downloadUrl, setDownloadUrl] = useState("");
  const [changelog, setChangelog] = useState("");
  const [universalPlatform, setUniversalPlatform] = useState(false);
  const [token, setToken] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [result, setResult] = useState<SubmissionSubmitResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copiedBody, setCopiedBody] = useState(false);

  useEffect(() => {
    if (!plugin) return;
    setChangelog(`申请收录 ${plugin.name} v${plugin.version}`);
    setUniversalPlatform(plugin.distribution === "ui_only" || plugin.kind === "ui_tool");
    setDownloadUrl("");
    setResult(null);
    setError(null);
    setCopiedBody(false);
  }, [plugin]);

  if (!plugin) return null;

  const applyPreset = (p: { provider: string; owner: string; repo: string }) => {
    setProvider(p.provider === "github" ? "github" : "gitee");
    setOwner(p.owner);
    setRepo(p.repo);
  };

  const handleSubmit = async () => {
    if (!owner.trim() || !repo.trim()) {
      setError("请填写目标市场仓库的 Owner 和仓库名");
      return;
    }
    if (!downloadUrl.trim()) {
      setError("请先将打包后的 .dtplugin 上传至你的 Release 或对象存储，并填入公网下载直链");
      return;
    }
    setError(null);
    setResult(null);
    setSubmitting(true);
    try {
      const res = await apiBridge.submitPluginSubmission({
        pluginId: plugin.id,
        provider,
        owner: owner.trim(),
        repo: repo.trim(),
        downloadUrl: downloadUrl.trim(),
        changelog: changelog.trim(),
        universalPlatform,
        token: token.trim() || null,
      });
      setResult(res);
      if (res.mode === "browser_prefill") {
        void navigator.clipboard.writeText(res.body);
        setCopiedBody(true);
        window.open(res.issueUrl, "_blank", "noopener,noreferrer");
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-2xl max-h-[88vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] flex flex-col overflow-hidden">
        <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#ECFDF5] via-white to-[#F8FAFF] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#059669] to-[#10B981] text-white flex items-center justify-center shrink-0 shadow-sm">
              <Send className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <h3 className="text-[15px] font-bold text-[#0F172A] truncate">
                申请发布到插件市场：{plugin.name}
              </h3>
              <p className="text-[11.5px] text-[#64748B] mt-0.5 font-mono truncate">
                {plugin.id} · v{plugin.version} · 自动打包并生成 SHA-256 申请单
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] inline-flex items-center justify-center"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto p-6 space-y-4 bg-[#F8FAFD]">
          {error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span>{error}</span>
            </div>
          )}

          {/* Quick Target Select */}
          <div className="space-y-2">
            <div className="text-[12px] font-semibold text-[#334155]">
              选择目标市场仓库（官方源或任意第三方自建市场）
            </div>
            <div className="flex flex-wrap gap-1.5">
              {PRESET_MARKETS.map((pm) => (
                <button
                  key={pm.key}
                  type="button"
                  onClick={() => applyPreset(pm)}
                  className={`h-7 px-2.5 rounded-lg text-[11.5px] font-medium border transition-colors ${
                    provider === pm.provider && owner === pm.owner && repo === pm.repo
                      ? "bg-[#EBF3FF] border-[#1A73F8] text-[#1A73F8]"
                      : "bg-white border-[#DCE6F5] text-[#475569] hover:border-[#93C5FD]"
                  }`}
                >
                  {pm.label}
                </button>
              ))}
              {targets
                .filter(
                  (t) =>
                    !PRESET_MARKETS.some(
                      (pm) => pm.provider === t.provider && pm.owner === t.owner && pm.repo === t.repo
                    )
                )
                .map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => applyPreset(t)}
                    className={`h-7 px-2.5 rounded-lg text-[11.5px] font-medium border transition-colors ${
                      provider === t.provider && owner === t.owner && repo === t.repo
                        ? "bg-[#EBF3FF] border-[#1A73F8] text-[#1A73F8]"
                        : "bg-white border-[#DCE6F5] text-[#475569] hover:border-[#93C5FD]"
                    }`}
                  >
                    {t.name}
                  </button>
                ))}
            </div>

            <div className="grid grid-cols-3 gap-2.5 pt-1">
              <label className="space-y-1 block">
                <span className="text-[11px] font-semibold text-[#64748B]">平台</span>
                <select
                  value={provider}
                  onChange={(e) => setProvider(e.target.value === "github" ? "github" : "gitee")}
                  className="w-full h-8 px-2.5 rounded-lg border border-[#DCE6F5] bg-white text-[12px] font-semibold"
                >
                  <option value="gitee">Gitee</option>
                  <option value="github">GitHub</option>
                </select>
              </label>
              <label className="space-y-1 block">
                <span className="text-[11px] font-semibold text-[#64748B]">Owner / 组织</span>
                <input
                  type="text"
                  value={owner}
                  onChange={(e) => setOwner(e.target.value)}
                  className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-white text-[12px] font-mono outline-none focus:border-[#1A73F8]"
                />
              </label>
              <label className="space-y-1 block">
                <span className="text-[11px] font-semibold text-[#64748B]">仓库名</span>
                <input
                  type="text"
                  value={repo}
                  onChange={(e) => setRepo(e.target.value)}
                  className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-white text-[12px] font-mono outline-none focus:border-[#1A73F8]"
                />
              </label>
            </div>
          </div>

          <label className="space-y-1 block">
            <span className="text-[12px] font-semibold text-[#334155]">
              .dtplugin 安装包公网下载直链（必填）
            </span>
            <input
              type="text"
              value={downloadUrl}
              onChange={(e) => setDownloadUrl(e.target.value)}
              placeholder="例如 https://github.com/yourname/my-plugin/releases/download/v1.0.0/my-plugin.dtplugin"
              className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-white text-[12px] font-mono outline-none focus:border-[#1A73F8]"
            />
          </label>

          <label className="space-y-1 block">
            <span className="text-[12px] font-semibold text-[#334155]">更新说明 / 插件亮点</span>
            <textarea
              rows={3}
              value={changelog}
              onChange={(e) => setChangelog(e.target.value)}
              className="w-full p-3 rounded-xl border border-[#DCE6F5] bg-white text-[12.5px] outline-none focus:border-[#1A73F8]"
            />
          </label>

          <label className="space-y-1 block">
            <span className="text-[11.5px] font-semibold text-[#64748B] flex items-center justify-between">
              <span className="inline-flex items-center gap-1">
                <KeyRound className="w-3 h-3" />
                个人 Token（可选，留空则打开浏览器免 Token 提交）
              </span>
              <span className="font-normal text-[#94A3B8]">不要求仓库写权限</span>
            </span>
            <input
              type="password"
              value={token}
              onChange={(e) => setToken(e.target.value)}
              placeholder="留空即可，软件会自动打开预填好的 Issue 页面"
              className="w-full h-8 px-3 rounded-lg border border-[#DCE6F5] bg-white text-[12px] font-mono outline-none focus:border-[#1A73F8]"
            />
          </label>

          <label className="flex items-center gap-2 text-[12px] text-[#475569] cursor-pointer">
            <input
              type="checkbox"
              checked={universalPlatform}
              onChange={(e) => setUniversalPlatform(e.target.checked)}
              className="accent-[#059669]"
            />
            标记为全平台通用包（`platform: *`）
          </label>

          {result && (
            <div className="p-4 rounded-xl bg-[#ECFDF5] border border-[#A7F3D0] text-[#065F46] text-[12px] space-y-2">
              <div className="flex items-center gap-1.5 font-semibold">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                <span>
                  {result.mode === "api_created"
                    ? "已通过 API 自动提交审核申请 Issue！"
                    : "已生成申请单并尝试打开浏览器（正文已复制到剪贴板）"}
                </span>
              </div>
              <div className="text-[11px] font-mono break-all opacity-85">
                本地包：{result.packagePath}
              </div>
              <div className="text-[11px] font-mono break-all opacity-85">
                SHA-256：{result.sha256}
              </div>
              <div className="flex flex-wrap gap-2 pt-1">
                <a
                  href={result.issueUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="h-7 px-3 rounded-lg bg-white border border-[#A7F3D0] text-[#047857] text-[11.5px] font-medium inline-flex items-center gap-1"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  打开 Issue 页面
                </a>
                <button
                  type="button"
                  onClick={() => {
                    void navigator.clipboard.writeText(result.body);
                    setCopiedBody(true);
                    setTimeout(() => setCopiedBody(false), 1500);
                  }}
                  className="h-7 px-3 rounded-lg bg-white border border-[#A7F3D0] text-[#047857] text-[11.5px] font-medium inline-flex items-center gap-1"
                >
                  {copiedBody ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                  {copiedBody ? "已复制正文" : "复制申请单正文"}
                </button>
              </div>
            </div>
          )}
        </div>

        <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex items-center justify-end gap-2 shrink-0">
          <button
            type="button"
            onClick={onClose}
            className="h-8 px-4 rounded-lg border border-[#DCE6F5] bg-white hover:bg-[#F1F5F9] text-[12.5px] font-medium text-[#475569]"
          >
            关闭
          </button>
          <button
            type="button"
            disabled={submitting}
            onClick={() => void handleSubmit()}
            className="h-8 px-4 rounded-lg bg-[#059669] hover:bg-[#047857] text-white text-[12.5px] font-semibold inline-flex items-center gap-1.5 disabled:opacity-50"
          >
            {submitting ? (
              <>
                <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                <span>打包并生成申请...</span>
              </>
            ) : (
              <>
                <Send className="w-3.5 h-3.5" />
                <span>提交发布申请</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};

interface ReviewQueueModalProps {
  open: boolean;
  targets: PublisherTarget[];
  onClose: () => void;
  onReloadPlugins: () => Promise<void>;
}

export const ReviewQueueModal: React.FC<ReviewQueueModalProps> = ({
  open,
  targets,
  onClose,
  onReloadPlugins,
}) => {
  const [sourceFilterIds, setSourceFilterIds] = useState<string[]>([]);
  const [items, setItems] = useState<PluginSubmissionItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [bannerMsg, setBannerMsg] = useState<string | null>(null);

  const [downloadedMap, setDownloadedMap] = useState<Record<string, ReviewDownloadResult>>({});
  const [publishTargetMap, setPublishTargetMap] = useState<Record<string, string[]>>({});
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [rejectingKey, setRejectingKey] = useState<string | null>(null);
  const [rejectReason, setRejectReason] = useState("");
  const [approveResultsMap, setApproveResultsMap] = useState<Record<string, PublishTargetResult[]>>({});

  const itemKey = (it: PluginSubmissionItem) => `${it.sourceTargetId}#${it.issueNumber}`;

  const fetchQueue = async (filterIds?: string[]) => {
    setLoading(true);
    setError(null);
    try {
      const list = await apiBridge.listPendingSubmissions(
        filterIds && filterIds.length > 0 ? filterIds : null
      );
      setItems(list);
      // Default publish targets = the source target itself (admin can pick one or multiple!)
      setPublishTargetMap((prev) => {
        const next = { ...prev };
        for (const it of list) {
          const k = itemKey(it);
          if (!next[k]) {
            next[k] = [it.sourceTargetId];
          }
        }
        return next;
      });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!open) return;
    const enabled = targets.filter((t) => t.enabled).map((t) => t.id);
    setSourceFilterIds(enabled);
    setBannerMsg(null);
    void fetchQueue(enabled);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  if (!open) return null;

  const toggleSourceFilter = (id: string) => {
    const next = sourceFilterIds.includes(id)
      ? sourceFilterIds.filter((x) => x !== id)
      : [...sourceFilterIds, id];
    setSourceFilterIds(next);
  };

  const togglePublishTarget = (k: string, targetId: string) => {
    setPublishTargetMap((prev) => {
      const cur = prev[k] || [];
      return {
        ...prev,
        [k]: cur.includes(targetId)
          ? cur.filter((x) => x !== targetId)
          : [...cur, targetId],
      };
    });
  };

  const handleDownload = async (it: PluginSubmissionItem) => {
    const k = itemKey(it);
    setBusyKey(`dl:${k}`);
    setError(null);
    setBannerMsg(null);
    try {
      const res = await apiBridge.downloadSubmissionForReview(
        it.downloadUrl,
        it.sha256,
        it.pluginId,
        it.version
      );
      setDownloadedMap((prev) => ({ ...prev, [k]: res }));
      setBannerMsg(
        res.sha256Matched
          ? `已下载「${it.pluginName}」并完成 SHA-256 校验（一致）`
          : `警告：「${it.pluginName}」SHA-256 校验不匹配！请谨慎核查`
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyKey(null);
    }
  };

  const handleTrialInstall = async (it: PluginSubmissionItem) => {
    const k = itemKey(it);
    const dl = downloadedMap[k];
    if (!dl) return;
    setBusyKey(`try:${k}`);
    setError(null);
    try {
      await apiBridge.installPluginFromLocalPackage(dl.filePath);
      await onReloadPlugins();
      setBannerMsg(`已将「${it.pluginName}」试装到本地，请在插件列表检查后再决定是否通过`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyKey(null);
    }
  };

  const handleApprove = async (it: PluginSubmissionItem) => {
    const k = itemKey(it);
    const chosen = publishTargetMap[k] || [];
    if (chosen.length === 0) {
      setError("请至少勾选一个要合并发布的目标市场源");
      return;
    }
    setBusyKey(`ok:${k}`);
    setError(null);
    setBannerMsg(null);
    try {
      const results = await apiBridge.approveAndMergeSubmission({
        submissionTargetId: it.sourceTargetId,
        issueNumber: it.issueNumber,
        publishTargetIds: chosen,
        downloadUrl: it.downloadUrl,
        expectedSha256: it.sha256,
        pluginId: it.pluginId,
        pluginName: it.pluginName,
        version: it.version,
        description: it.description,
        author: it.author,
        category: it.category,
        icon: it.icon,
        kind: it.kind,
        platform: it.platform,
        changelog: it.changelog,
        openSource: it.openSource,
        distribution: it.distribution,
        repoUrl: it.repoUrl ?? null,
      });
      setApproveResultsMap((prev) => ({ ...prev, [k]: results }));
      const okCount = results.filter((r) => r.ok).length;
      if (okCount > 0) {
        setBannerMsg(
          `「${it.pluginName}」v${it.version} 已合并发布至 ${okCount}/${results.length} 个市场源，并自动关闭原申请 Issue`
        );
      } else {
        setError(`合并发布全部失败：${results.map((r) => `${r.targetName}: ${r.message}`).join("；")}`);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyKey(null);
    }
  };

  const handleReject = async (it: PluginSubmissionItem) => {
    const k = itemKey(it);
    setBusyKey(`rej:${k}`);
    setError(null);
    try {
      await apiBridge.rejectSubmission({
        submissionTargetId: it.sourceTargetId,
        issueNumber: it.issueNumber,
        reason: rejectReason.trim() || "未通过审核",
      });
      setRejectingKey(null);
      setRejectReason("");
      setItems((prev) => prev.filter((x) => itemKey(x) !== k));
      setBannerMsg(`已驳回申请 #${it.issueNumber} 并关闭 Issue`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyKey(null);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-4xl h-[86vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#EEF2FF] via-white to-[#F8FAFF] flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#4F46E5] to-[#6366F1] text-white flex items-center justify-center shrink-0 shadow-sm">
              <ClipboardCheck className="w-[18px] h-[18px]" />
            </div>
            <div>
              <h3 className="text-[15.5px] font-bold text-[#0F172A]">
                插件审核队列
              </h3>
              <p className="text-[12px] text-[#64748B] mt-0.5">
                支持审核任意自己维护的 GitHub / Gitee 市场源，通过后可自由勾选合并至单个或多个市场源
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void apiBridge.openReviewsDir()}
              className="h-8 px-3 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#475569] text-[12px] font-medium inline-flex items-center gap-1.5"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              审核目录
            </button>
            <button
              type="button"
              disabled={loading}
              onClick={() => void fetchQueue(sourceFilterIds)}
              className="h-8 px-3 rounded-lg bg-[#4F46E5] hover:bg-[#4338CA] text-white text-[12px] font-medium inline-flex items-center gap-1.5 disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              刷新队列
            </button>
            <button
              type="button"
              onClick={onClose}
              className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] inline-flex items-center justify-center"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Source filter bar */}
        {targets.length > 0 && (
          <div className="px-6 py-2.5 border-b border-[#EDF2FA] bg-[#FAFCFF] flex flex-wrap items-center gap-2 shrink-0">
            <span className="text-[11.5px] font-semibold text-[#64748B]">拉取来源：</span>
            {targets.map((t) => {
              const active = sourceFilterIds.includes(t.id);
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => toggleSourceFilter(t.id)}
                  className={`h-6 px-2.5 rounded-full text-[11px] font-medium border transition-colors ${
                    active
                      ? t.provider === "gitee"
                        ? "bg-[#FEF2F2] border-[#FCA5A5] text-[#B91C1C]"
                        : "bg-[#E2E8F0] border-[#64748B] text-[#0F172A]"
                      : "bg-white border-[#E2E8F0] text-[#94A3B8]"
                  }`}
                >
                  {t.provider.toUpperCase()} · {t.owner}/{t.repo}
                </button>
              );
            })}
          </div>
        )}

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4 bg-[#F8FAFD]">
          {error && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center gap-2">
              <AlertCircle className="w-4 h-4 shrink-0" />
              <span className="break-all">{error}</span>
            </div>
          )}
          {bannerMsg && (
            <div className="px-3.5 py-2.5 rounded-xl bg-[#ECFDF5] border border-[#A7F3D0] text-[#065F46] text-[12px] flex items-center gap-2">
              <CheckCircle2 className="w-4 h-4 shrink-0" />
              <span>{bannerMsg}</span>
            </div>
          )}

          {targets.length === 0 ? (
            <div className="py-16 text-center text-[13px] text-[#64748B]">
              尚未在「发布配置」中添加任何 GitHub / Gitee 仓库，请先配置至少一个仓库作为审核源
            </div>
          ) : loading ? (
            <div className="py-16 text-center space-y-2 text-[#64748B]">
              <RefreshCw className="w-5 h-5 animate-spin mx-auto text-[#4F46E5]" />
              <div className="text-[13px]">正在拉取待审核申请...</div>
            </div>
          ) : items.length === 0 ? (
            <div className="py-16 text-center border border-dashed border-[#CBD5E1] rounded-2xl bg-white space-y-1.5">
              <ClipboardCheck className="w-7 h-7 text-[#94A3B8] mx-auto" />
              <div className="text-[13.5px] font-semibold text-[#334155]">
                当前没有待审核的插件申请
              </div>
              <div className="text-[12px] text-[#94A3B8]">
                社区开发者提交带 `plugin-submission` 标签的 Issue 后会自动出现在这里
              </div>
            </div>
          ) : (
            items.map((it) => {
              const k = itemKey(it);
              const dl = downloadedMap[k];
              const chosenTargets = publishTargetMap[k] || [];
              const approveRes = approveResultsMap[k];

              return (
                <div
                  key={k}
                  className="rounded-2xl border border-[#DCE6F5] bg-white shadow-[0_2px_10px_rgba(15,23,42,0.03)] overflow-hidden"
                >
                  <div className="px-4 py-3 border-b border-[#EDF2FA] bg-[#FAFCFF] flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <span
                        className={`px-1.5 py-0.5 rounded text-[10px] font-bold uppercase ${
                          it.provider === "gitee"
                            ? "bg-[#C71D23] text-white"
                            : "bg-[#0F172A] text-white"
                        }`}
                      >
                        {it.provider}
                      </span>
                      <span className="text-[13.5px] font-bold text-[#0F172A]">
                        {it.pluginName}
                      </span>
                      <span className="px-2 py-0.5 rounded-full bg-[#EBF3FF] text-[#1A73F8] text-[10.5px] font-mono font-semibold">
                        v{it.version}
                      </span>
                      <span className="px-2 py-0.5 rounded-full bg-[#F1F5F9] text-[#475569] text-[10.5px] font-mono">
                        {it.platform}
                      </span>
                    </div>
                    <a
                      href={it.issueUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="text-[11.5px] text-[#64748B] hover:text-[#1A73F8] font-mono inline-flex items-center gap-1"
                    >
                      <span>
                        {it.owner}/{it.repo} #{it.issueNumber}
                      </span>
                      <ExternalLink className="w-3 h-3" />
                    </a>
                  </div>

                  <div className="p-4 space-y-3 text-[12px]">
                    <div className="flex flex-wrap gap-x-5 gap-y-1 text-[#475569]">
                      <span>
                        <strong className="text-[#0F172A]">ID：</strong>
                        <span className="font-mono">{it.pluginId}</span>
                      </span>
                      <span>
                        <strong className="text-[#0F172A]">提交人：</strong>@{it.issueAuthor}
                      </span>
                      <span>
                        <strong className="text-[#0F172A]">分类：</strong>
                        {it.category}
                      </span>
                    </div>

                    {it.changelog && (
                      <div className="px-3 py-2 rounded-lg bg-[#F8FAFC] border border-[#EDF2FA] text-[#334155]">
                        {it.changelog}
                      </div>
                    )}

                    <div className="space-y-1 font-mono text-[11px] text-[#64748B]">
                      <div className="truncate" title={it.downloadUrl}>
                        下载：{it.downloadUrl}
                      </div>
                      {it.repoUrl && (
                        <div className="truncate">
                          开源地址：
                          <a
                            href={it.repoUrl}
                            target="_blank"
                            rel="noreferrer"
                            className="text-[#1A73F8] hover:underline"
                          >
                            {it.repoUrl}
                          </a>
                        </div>
                      )}
                      {it.sha256 && <div className="break-all">SHA-256：{it.sha256}</div>}
                    </div>

                    {dl && (
                      <div
                        className={`px-3 py-2 rounded-lg border text-[11.5px] flex items-center justify-between gap-2 ${
                          dl.sha256Matched
                            ? "bg-[#ECFDF5] border-[#A7F3D0] text-[#065F46]"
                            : "bg-[#FEF2F2] border-[#FECACA] text-[#991B1B]"
                        }`}
                      >
                        <span className="inline-flex items-center gap-1.5 font-medium">
                          <ShieldCheck className="w-4 h-4 shrink-0" />
                          {dl.sha256Matched
                            ? `已下载并校验通过 (${(dl.sizeBytes / 1024).toFixed(1)} KB)`
                            : `SHA-256 校验失败！（实际 ${dl.sha256.slice(0, 16)}...）`}
                        </span>
                        <button
                          type="button"
                          disabled={busyKey !== null}
                          onClick={() => void handleTrialInstall(it)}
                          className="h-6 px-2.5 rounded bg-white border border-current/20 font-medium inline-flex items-center gap-1"
                        >
                          <Package className="w-3 h-3" />
                          试装到本地
                        </button>
                      </div>
                    )}

                    {/* Multi-select publish targets */}
                    <div className="pt-1 space-y-1.5">
                      <div className="text-[11.5px] font-semibold text-[#334155]">
                        审核通过后合并发布至（可单选或多选）：
                      </div>
                      <div className="flex flex-wrap gap-2">
                        {targets.map((t) => {
                          const checked = chosenTargets.includes(t.id);
                          return (
                            <label
                              key={t.id}
                              className={`h-7 px-2.5 rounded-lg border text-[11.5px] font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors ${
                                checked
                                  ? "bg-[#EBF3FF] border-[#1A73F8] text-[#1A73F8]"
                                  : "bg-white border-[#DCE6F5] text-[#475569]"
                              }`}
                            >
                              <input
                                type="checkbox"
                                checked={checked}
                                onChange={() => togglePublishTarget(k, t.id)}
                                className="accent-[#1A73F8]"
                              />
                              <span>
                                {t.provider.toUpperCase()} · {t.name}
                              </span>
                            </label>
                          );
                        })}
                      </div>
                    </div>

                    {approveRes && (
                      <div className="space-y-1 pt-1">
                        {approveRes.map((r) => (
                          <div
                            key={r.targetId}
                            className={`px-3 py-1.5 rounded-lg text-[11.5px] ${
                              r.ok
                                ? "bg-[#ECFDF5] text-[#065F46]"
                                : "bg-[#FEF2F2] text-[#991B1B]"
                            }`}
                          >
                            {r.ok ? "✓" : "✗"} {r.targetName} ({r.provider})：{r.message}
                          </div>
                        ))}
                      </div>
                    )}

                    {rejectingKey === k ? (
                      <div className="flex items-center gap-2 pt-2 border-t border-[#EDF2FA]">
                        <input
                          type="text"
                          value={rejectReason}
                          onChange={(e) => setRejectReason(e.target.value)}
                          placeholder="输入驳回原因..."
                          className="flex-1 h-8 px-3 rounded-lg border border-[#FECACA] text-[12px] outline-none focus:border-[#DC2626]"
                        />
                        <button
                          type="button"
                          disabled={busyKey !== null}
                          onClick={() => void handleReject(it)}
                          className="h-8 px-3 rounded-lg bg-[#DC2626] text-white text-[12px] font-medium"
                        >
                          确认驳回
                        </button>
                        <button
                          type="button"
                          onClick={() => setRejectingKey(null)}
                          className="h-8 px-3 rounded-lg border border-[#DCE6F5] text-[12px] text-[#475569]"
                        >
                          取消
                        </button>
                      </div>
                    ) : (
                      <div className="flex flex-wrap items-center justify-end gap-2 pt-2 border-t border-[#EDF2FA]">
                        <button
                          type="button"
                          disabled={busyKey !== null}
                          onClick={() => void handleDownload(it)}
                          className="h-8 px-3 rounded-lg bg-[#F1F5F9] hover:bg-[#E2E8F0] text-[#334155] text-[12px] font-medium inline-flex items-center gap-1.5"
                        >
                          <Download className="w-3.5 h-3.5" />
                          {busyKey === `dl:${k}` ? "下载中..." : "下载并校验"}
                        </button>
                        <button
                          type="button"
                          disabled={busyKey !== null}
                          onClick={() => {
                            setRejectingKey(k);
                            setRejectReason("");
                          }}
                          className="h-8 px-3 rounded-lg bg-[#FEF2F2] hover:bg-[#FEE2E2] text-[#DC2626] text-[12px] font-medium inline-flex items-center gap-1.5"
                        >
                          <XCircle className="w-3.5 h-3.5" />
                          驳回
                        </button>
                        <button
                          type="button"
                          disabled={busyKey !== null || chosenTargets.length === 0}
                          onClick={() => void handleApprove(it)}
                          className="h-8 px-3.5 rounded-lg bg-[#059669] hover:bg-[#047857] text-white text-[12px] font-semibold inline-flex items-center gap-1.5 disabled:opacity-50"
                        >
                          <Rocket className="w-3.5 h-3.5" />
                          {busyKey === `ok:${k}`
                            ? "合并发布中..."
                            : `通过并合并 (${chosenTargets.length})`}
                        </button>
                      </div>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
