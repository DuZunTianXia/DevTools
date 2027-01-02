import React, { useEffect, useMemo, useState } from "react";
import {
  Puzzle,
  RefreshCw,
  FolderOpen,
  Play,
  Trash2,
  Search,
  Shield,
  Terminal,
  Code2,
  ArrowUpRight,
  Copy,
  Check,
  Clock,
  Sparkles,
  AlertCircle,
  CheckCircle2,
  X,
  Blocks,
  Hammer,
  Zap,
  SlidersHorizontal,
  BookOpen,
  RotateCcw,
  Save,
  Eye,
  EyeOff,
  Store,
  Download,
  Upload,
  Package,
  Globe,
  Lock,
  ArrowUpCircle,
  Plus,
  Rocket,
  ClipboardCheck,
  Send,
} from "lucide-react";
import {
  MarketFetchResult,
  MarketPluginItem,
  MarketSource,
  PluginActionDef,
  PluginInvokeResult,
  PluginRecord,
  PluginSettingField,
  PublisherTarget,
} from "../types/domain";
import {
  PublisherConfigModal,
  PublishPluginModal,
} from "../components/PluginPublisherModals";
import {
  SubmitPluginModal,
  ReviewQueueModal,
} from "../components/PluginReviewModals";
import { ConfirmModal } from "../components/ConfirmModal";
import { apiBridge } from "../services/bridge";
import {
  PERMISSION_META,
  PLATFORM_LABELS,
  resolvePluginIcon,
} from "../plugins/registry";

export interface PluginsViewProps {
  plugins: PluginRecord[];
  loading: boolean;
  initialPluginId?: string | null;
  onConsumeInitialPlugin?: () => void;
  onReload: () => Promise<void>;
  onTogglePlugin: (pluginId: string, enabled: boolean) => Promise<void>;
  onCreateSamplePlugin: (
    template: "rust-native" | "python-toolbox" | "node-toolbox" | "hybrid-ui"
  ) => Promise<void>;
  onUninstallPlugin: (pluginId: string) => Promise<void>;
  onOpenPluginsDir: () => Promise<void>;
  onOpenUiPlugin: (pluginId: string) => void;
}

type ViewMode = "installed" | "market";
type FilterTab = "all" | "builtin" | "external" | "enabled";
type MarketFilterTab = "all" | "updates" | "open" | "closed" | "not_installed";

function formatOutputText(raw: string): string {
  const trimmed = raw.trim();
  if (
    (trimmed.startsWith("{") && trimmed.endsWith("}")) ||
    (trimmed.startsWith("[") && trimmed.endsWith("]"))
  ) {
    try {
      return JSON.stringify(JSON.parse(trimmed), null, 2);
    } catch {
      return raw;
    }
  }
  return raw;
}

interface DocSection {
  id: string;
  title: string;
  content: string;
}

function splitMarkdownSections(md: string): DocSection[] {
  const lines = md.split(/\r?\n/);
  const sections: DocSection[] = [];
  let currentTitle = "概览";
  let currentLines: string[] = [];

  const flush = () => {
    const body = currentLines.join("\n").trim();
    if (body) {
      sections.push({
        id: `doc-sec-${sections.length}`,
        title: currentTitle,
        content: body,
      });
    }
  };

  for (const line of lines) {
    if (line.startsWith("## ")) {
      flush();
      currentTitle = line.replace(/^##\s+/, "").trim();
      currentLines = [line];
    } else {
      currentLines.push(line);
    }
  }
  flush();
  return sections;
}

function renderInlineMarkdown(text: string): React.ReactNode {
  const parts = text.split(/(`[^`]+`|\*\*[^*]+\*\*)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length >= 2) {
      return (
        <code
          key={idx}
          className="px-1.5 py-[1px] mx-0.5 rounded bg-[#F1F5F9] border border-[#E2E8F0] font-mono text-[11.5px] text-[#0F172A]"
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length >= 4) {
      return (
        <strong key={idx} className="font-semibold text-[#0F172A]">
          {part.slice(2, -2)}
        </strong>
      );
    }
    return <React.Fragment key={idx}>{part}</React.Fragment>;
  });
}

const MarkdownBlock: React.FC<{ text: string }> = ({ text }) => {
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const blocks = useMemo(() => {
    const result: Array<
      | { kind: "code"; lang: string; code: string }
      | { kind: "table"; headers: string[]; rows: string[][] }
      | { kind: "text"; lines: string[] }
    > = [];
    const lines = text.split(/\r?\n/);
    let i = 0;
    let textBuf: string[] = [];

    const flushText = () => {
      if (textBuf.length > 0) {
        result.push({ kind: "text", lines: textBuf });
        textBuf = [];
      }
    };

    const splitRow = (row: string) =>
      row
        .trim()
        .replace(/^\|/, "")
        .replace(/\|$/, "")
        .split("|")
        .map((c) => c.trim());

    while (i < lines.length) {
      const trimmed = lines[i].trim();
      if (trimmed.startsWith("```")) {
        flushText();
        const lang = trimmed.slice(3).trim();
        const codeBuf: string[] = [];
        i += 1;
        while (i < lines.length && !lines[i].trim().startsWith("```")) {
          codeBuf.push(lines[i]);
          i += 1;
        }
        i += 1;
        result.push({ kind: "code", lang, code: codeBuf.join("\n") });
        continue;
      }

      if (
        trimmed.startsWith("|") &&
        i + 1 < lines.length &&
        /^\|[\s:|\-]+\|?$/.test(lines[i + 1].trim())
      ) {
        flushText();
        const headers = splitRow(trimmed);
        i += 2;
        const rows: string[][] = [];
        while (i < lines.length && lines[i].trim().startsWith("|")) {
          rows.push(splitRow(lines[i]));
          i += 1;
        }
        result.push({ kind: "table", headers, rows });
        continue;
      }

      textBuf.push(lines[i]);
      i += 1;
    }
    flushText();
    return result;
  }, [text]);

  const copyCode = async (key: string, code: string) => {
    try {
      await navigator.clipboard.writeText(code);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey(null), 1500);
    } catch {
      // ignore
    }
  };

  return (
    <div className="space-y-4 text-[13px] leading-[1.7] text-[#334155]">
      {blocks.map((blk, idx) => {
        if (blk.kind === "code") {
          const key = `code-${idx}`;
          return (
            <div
              key={key}
              className="rounded-xl overflow-hidden border border-[#1E293B]/90 bg-[#0F172A] shadow-[0_4px_14px_rgba(15,23,42,0.10)]"
            >
              <div className="px-3.5 py-2 bg-[#1E293B]/90 border-b border-white/5 flex items-center justify-between text-[11px] text-[#94A3B8]">
                <div className="flex items-center gap-2">
                  <span className="inline-flex items-center gap-1">
                    <span className="w-2 h-2 rounded-full bg-[#F87171]/70" />
                    <span className="w-2 h-2 rounded-full bg-[#FBBF24]/70" />
                    <span className="w-2 h-2 rounded-full bg-[#34D399]/70" />
                  </span>
                  <span className="font-mono uppercase tracking-wider text-[10.5px] px-1.5 py-0.5 rounded bg-white/5 text-[#CBD5E1]">
                    {blk.lang || "text"}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={() => void copyCode(key, blk.code)}
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md hover:bg-white/10 hover:text-white transition-colors"
                >
                  {copiedKey === key ? (
                    <>
                      <Check className="w-3 h-3 text-[#34D399]" />
                      <span className="text-[#34D399]">已复制</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3" />
                      <span>复制</span>
                    </>
                  )}
                </button>
              </div>
              <pre className="p-4 overflow-x-auto text-[12px] font-mono text-[#E2E8F0] leading-[1.65]">
                <code>{blk.code}</code>
              </pre>
            </div>
          );
        }

        if (blk.kind === "table") {
          return (
            <div
              key={`tbl-${idx}`}
              className="overflow-x-auto rounded-xl border border-[#DCE6F5] bg-white shadow-[0_1px_4px_rgba(15,23,42,0.03)]"
            >
              <table className="w-full border-collapse text-left text-[12.5px]">
                <thead>
                  <tr className="bg-[#F4F7FC] border-b border-[#DCE6F5]">
                    {blk.headers.map((h, hIdx) => (
                      <th
                        key={hIdx}
                        className="px-3.5 py-2.5 font-semibold text-[#0F172A] whitespace-nowrap"
                      >
                        {renderInlineMarkdown(h)}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#EEF2F7]">
                  {blk.rows.map((row, rIdx) => (
                    <tr
                      key={rIdx}
                      className={rIdx % 2 === 1 ? "bg-[#FAFCFF] hover:bg-[#F1F6FE]" : "hover:bg-[#F1F6FE]"}
                    >
                      {row.map((cell, cIdx) => (
                        <td key={cIdx} className="px-3.5 py-2.5 text-[#334155] align-top">
                          {renderInlineMarkdown(cell)}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          );
        }

        return (
          <div key={`txt-${idx}`} className="space-y-2">
            {blk.lines.map((line, lIdx) => {
              const trimmed = line.trim();
              if (!trimmed) return null;
              if (trimmed.startsWith("# ")) {
                return (
                  <h2
                    key={lIdx}
                    className="text-[20px] font-bold text-[#0F172A] pb-2.5 mb-1 border-b border-[#E5ECF6] tracking-tight"
                  >
                    {renderInlineMarkdown(trimmed.slice(2))}
                  </h2>
                );
              }
              if (trimmed.startsWith("## ")) {
                return (
                  <h3
                    key={lIdx}
                    className="text-[16px] font-bold text-[#0F172A] pt-2 pb-1 flex items-center gap-2"
                  >
                    <span className="w-1 h-4 rounded-full bg-[#1A73F8] shrink-0" />
                    <span>{renderInlineMarkdown(trimmed.slice(3))}</span>
                  </h3>
                );
              }
              if (trimmed.startsWith("### ")) {
                return (
                  <h4
                    key={lIdx}
                    className="text-[14px] font-semibold text-[#1A73F8] pt-1.5"
                  >
                    {renderInlineMarkdown(trimmed.slice(4))}
                  </h4>
                );
              }
              if (trimmed.startsWith("> ")) {
                return (
                  <blockquote
                    key={lIdx}
                    className="pl-3.5 pr-3 py-2.5 border-l-[3px] border-[#1A73F8] bg-[#F4F8FF] rounded-r-xl text-[#475569] text-[12.5px] leading-relaxed"
                  >
                    {renderInlineMarkdown(trimmed.slice(2))}
                  </blockquote>
                );
              }
              if (trimmed.startsWith("- ") || trimmed.startsWith("* ")) {
                return (
                  <div key={lIdx} className="flex items-start gap-2 pl-1">
                    <span className="text-[#1A73F8] font-bold mt-[1px]">•</span>
                    <span>{renderInlineMarkdown(trimmed.slice(2))}</span>
                  </div>
                );
              }
              if (/^\d+\.\s/.test(trimmed)) {
                const m = trimmed.match(/^(\d+\.)\s+(.*)$/);
                return (
                  <div key={lIdx} className="flex items-start gap-2 pl-1">
                    <span className="text-[#1A73F8] font-semibold shrink-0">
                      {m?.[1]}
                    </span>
                    <span>{renderInlineMarkdown(m?.[2] ?? trimmed)}</span>
                  </div>
                );
              }
              if (trimmed === "---") {
                return <div key={lIdx} className="h-px bg-[#E5ECF6] my-2" />;
              }
              return <p key={lIdx}>{renderInlineMarkdown(trimmed)}</p>;
            })}
          </div>
        );
      })}
    </div>
  );
};

export const PluginsView: React.FC<PluginsViewProps> = ({
  plugins,
  loading,
  initialPluginId,
  onConsumeInitialPlugin,
  onReload,
  onTogglePlugin,
  onCreateSamplePlugin,
  onUninstallPlugin,
  onOpenPluginsDir,
  onOpenUiPlugin,
}) => {
  const [viewMode, setViewMode] = useState<ViewMode>("installed");
  const [filter, setFilter] = useState<FilterTab>("all");
  const [marketFilter, setMarketFilter] = useState<MarketFilterTab>("all");
  const [search, setSearch] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [buildingId, setBuildingId] = useState<string | null>(null);
  const [packagingId, setPackagingId] = useState<string | null>(null);
  const [creatingTemplate, setCreatingTemplate] = useState<string | null>(null);
  const [confirmUninstallPlugin, setConfirmUninstallPlugin] =
    useState<PluginRecord | null>(null);
  const [confirmDeleteSourceIdx, setConfirmDeleteSourceIdx] = useState<
    number | null
  >(null);
  const [bannerError, setBannerError] = useState<string | null>(null);
  const [bannerSuccess, setBannerSuccess] = useState<string | null>(null);
  const [lastPackagePath, setLastPackagePath] = useState<string | null>(null);

  // Marketplace & Import state
  const [marketSources, setMarketSources] = useState<MarketSource[]>([]);
  const [marketResult, setMarketResult] = useState<MarketFetchResult | null>(
    null
  );
  const [marketLoading, setMarketLoading] = useState(false);
  const [installingMarketId, setInstallingMarketId] = useState<string | null>(
    null
  );
  const [showSourcesModal, setShowSourcesModal] = useState(false);
  const [draftSources, setDraftSources] = useState<MarketSource[]>([]);
  const [savingSources, setSavingSources] = useState(false);
  const [showImportModal, setShowImportModal] = useState(false);
  const [importTarget, setImportTarget] = useState("");
  const [importingPkg, setImportingPkg] = useState(false);

  // Plugin Publisher (GitHub & Gitee) state
  const [publisherTargets, setPublisherTargets] = useState<PublisherTarget[]>([]);
  const [showPublisherConfigModal, setShowPublisherConfigModal] = useState(false);
  const [publishingPlugin, setPublishingPlugin] = useState<PluginRecord | null>(null);
  const [submittingPlugin, setSubmittingPlugin] = useState<PluginRecord | null>(null);
  const [showReviewQueueModal, setShowReviewQueueModal] = useState(false);
  const [manageableTargetIds, setManageableTargetIds] = useState<string[]>([]);

  // Right contextual panel: RPC Runner
  const [selectedPluginId, setSelectedPluginId] = useState<string | null>(null);

  // Plugin Settings Modal state
  const [configModalPluginId, setConfigModalPluginId] = useState<string | null>(
    null
  );

  // RPC Runner state
  const [selectedActionId, setSelectedActionId] = useState<string>("");
  const [actionInput, setActionInput] = useState<string>("");
  const [runningAction, setRunningAction] = useState(false);
  const [invokeResult, setInvokeResult] = useState<PluginInvokeResult | null>(
    null
  );
  const [copiedOutput, setCopiedOutput] = useState(false);

  // Plugin Settings Drawer state
  const [settingsValues, setSettingsValues] = useState<Record<string, unknown>>(
    {}
  );
  const [loadingSettings, setLoadingSettings] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [revealedSecrets, setRevealedSecrets] = useState<
    Record<string, boolean>
  >({});

  // Built-in Dev Docs & Market Spec Modal (reads live .md files from App Data docs/ folder)
  const [showDocsModal, setShowDocsModal] = useState(false);
  const [activeDocTab, setActiveDocTab] = useState<"dev" | "market">("dev");
  const [docsContent, setDocsContent] = useState<string>("");
  const [docsPath, setDocsPath] = useState<string>("");
  const [docsLoading, setDocsLoading] = useState(false);
  const [copiedDocPath, setCopiedDocPath] = useState(false);
  const [copiedRegistryTpl, setCopiedRegistryTpl] = useState(false);
  const [activeDocSectionIdx, setActiveDocSectionIdx] = useState(0);

  const selectedPlugin = useMemo(
    () => plugins.find((p) => p.id === selectedPluginId) ?? null,
    [plugins, selectedPluginId]
  );

  const configModalPlugin = useMemo(
    () => plugins.find((p) => p.id === configModalPluginId) ?? null,
    [plugins, configModalPluginId]
  );

  const selectedAction: PluginActionDef | null = useMemo(() => {
    if (!selectedPlugin || selectedPlugin.actions.length === 0) return null;
    return (
      selectedPlugin.actions.find((a) => a.id === selectedActionId) ??
      selectedPlugin.actions[0]
    );
  }, [selectedPlugin, selectedActionId]);

  const docSections = useMemo(
    () => splitMarkdownSections(docsContent),
    [docsContent]
  );

  useEffect(() => {
    if (initialPluginId) {
      const target = plugins.find((p) => p.id === initialPluginId);
      if (target && target.actions.length > 0) {
        setSelectedPluginId(target.id);
        setSelectedActionId(target.actions[0]?.id ?? "");
        setInvokeResult(null);
      }
      onConsumeInitialPlugin?.();
    }
  }, [initialPluginId, plugins, onConsumeInitialPlugin]);

  useEffect(() => {
    if (selectedPlugin && selectedPlugin.actions.length > 0) {
      if (!selectedPlugin.actions.some((a) => a.id === selectedActionId)) {
        setSelectedActionId(selectedPlugin.actions[0].id);
      }
    }
  }, [selectedPlugin, selectedActionId]);

  // Load settings when opening plugin config modal
  useEffect(() => {
    if (!configModalPlugin) return;
    let cancelled = false;
    setLoadingSettings(true);
    setRevealedSecrets({});
    apiBridge
      .getPluginSettings(configModalPlugin.id)
      .then((vals) => {
        if (!cancelled) {
          setSettingsValues(vals ?? {});
          setLoadingSettings(false);
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setBannerError(e instanceof Error ? e.message : String(e));
          setLoadingSettings(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [configModalPlugin]);

  const loadMarketData = async () => {
    setMarketLoading(true);
    try {
      const [sources, res] = await Promise.all([
        apiBridge.listMarketSources(),
        apiBridge.fetchMarketPlugins(),
      ]);
      setMarketSources(sources);
      setMarketResult(res);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setMarketLoading(false);
    }
  };

  const refreshManageableTargets = () => {
    void apiBridge
      .listManageableTargetIds()
      .then((ids) => setManageableTargetIds(ids || []))
      .catch(() => setManageableTargetIds([]));
  };

  useEffect(() => {
    void apiBridge
      .getPublisherConfig()
      .then((cfg) => {
        setPublisherTargets(cfg.targets || []);
        if ((cfg.targets || []).some((t) => t.token && t.token.trim().length > 0)) {
          refreshManageableTargets();
        } else {
          setManageableTargetIds([]);
        }
      })
      .catch(() => {});
    void apiBridge
      .listMarketSources()
      .then((sources) => setMarketSources(sources || []))
      .catch(() => {});
  }, []);

  const manageableTargets = useMemo(
    () => publisherTargets.filter((t) => manageableTargetIds.includes(t.id)),
    [publisherTargets, manageableTargetIds]
  );
  const isMarketAdmin = manageableTargets.length > 0;

  const handleAddMarketSourceQuick = async (name: string, rawUrl: string) => {
    const trimmed = rawUrl.trim();
    if (!trimmed) return;
    const current = await apiBridge.listMarketSources();
    if (current.some((s) => s.url.trim() === trimmed)) {
      setBannerSuccess(`市场源「${name}」已在列表中`);
      return;
    }
    const next: MarketSource[] = [
      ...current,
      {
        id: `pub-${Date.now()}`,
        name: name || "插件市场源",
        url: trimmed,
        enabled: true,
      },
    ];
    const saved = await apiBridge.saveMarketSources(next);
    setMarketSources(saved);
    setBannerSuccess(`已将「${name}」加入本机市场源`);
  };

  useEffect(() => {
    if (viewMode === "market" && !marketResult && !marketLoading) {
      void loadMarketData();
    }
  }, [viewMode]);

  const marketPlugins = marketResult?.plugins ?? [];

  const marketCounts = useMemo(() => {
    const updates = marketPlugins.filter((p) => p.hasUpdate).length;
    const open = marketPlugins.filter((p) => p.openSource).length;
    const closed = marketPlugins.filter((p) => !p.openSource).length;
    const notInstalled = marketPlugins.filter((p) => !p.installedVersion).length;
    return {
      all: marketPlugins.length,
      updates,
      open,
      closed,
      notInstalled,
    };
  }, [marketPlugins]);

  const filteredMarketPlugins = useMemo(() => {
    const q = search.trim().toLowerCase();
    return marketPlugins.filter((p) => {
      if (marketFilter === "updates" && !p.hasUpdate) return false;
      if (marketFilter === "open" && !p.openSource) return false;
      if (marketFilter === "closed" && p.openSource) return false;
      if (marketFilter === "not_installed" && p.installedVersion) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.id.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.author.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q) ||
        p.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [marketPlugins, marketFilter, search]);

  const counts = useMemo(() => {
    const builtin = plugins.filter((p) => p.builtin).length;
    const external = plugins.filter((p) => !p.builtin).length;
    const enabled = plugins.filter((p) => p.enabled).length;
    return { all: plugins.length, builtin, external, enabled };
  }, [plugins]);

  const filteredPlugins = useMemo(() => {
    const q = search.trim().toLowerCase();
    return plugins.filter((p) => {
      if (filter === "builtin" && !p.builtin) return false;
      if (filter === "external" && p.builtin) return false;
      if (filter === "enabled" && !p.enabled) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.id.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.author.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q) ||
        p.permissions.some((perm) => perm.toLowerCase().includes(q))
      );
    });
  }, [plugins, filter, search]);

  const handleOpenDocs = async (tab: "dev" | "market" = "dev") => {
    setActiveDocTab(tab);
    setShowDocsModal(true);
    setDocsLoading(true);
    try {
      const res =
        tab === "market"
          ? await apiBridge.readPluginMarketSpec()
          : await apiBridge.readPluginDevGuide();
      setDocsContent(res.content);
      setDocsPath(res.path);
      setActiveDocSectionIdx(0);
    } catch (e) {
      setDocsContent(
        `# 加载文档失败\n\n${e instanceof Error ? e.message : String(e)}`
      );
    } finally {
      setDocsLoading(false);
    }
  };

  const handleCopyRegistryTemplate = async () => {
    const tpl = JSON.stringify(
      {
        schemaVersion: 1,
        name: "我的自建插件市场",
        description: "独立 GitHub 仓库或自建服务器托管的插件索引",
        plugins: [
          {
            id: "vendor.my-plugin",
            name: "示例插件",
            version: "1.0.0",
            description: "插件简介",
            author: "YourName",
            category: "开发工具",
            icon: "puzzle",
            kind: "hybrid",
            platforms: ["windows", "macos", "linux"],
            tags: ["example"],
            openSource: false,
            distribution: "precompiled",
            changelog: "首个发布版本",
            downloads: {
              windows: "./dist/vendor-my-plugin-v1.0.0-windows-x86_64.dtplugin",
              macos: "./dist/vendor-my-plugin-v1.0.0-macos-aarch64.dtplugin",
              linux: "./dist/vendor-my-plugin-v1.0.0-linux-x86_64.dtplugin",
            },
          },
        ],
      },
      null,
      2
    );
    try {
      await navigator.clipboard.writeText(tpl);
      setCopiedRegistryTpl(true);
      setBannerSuccess("已复制标准 registry.json 模板到剪贴板！");
      setTimeout(() => setCopiedRegistryTpl(false), 1800);
    } catch {
      // ignore
    }
  };

  const handleOpenDocsDir = async () => {
    setBannerError(null);
    try {
      await apiBridge.openDocsDir();
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleCopyDocPath = async () => {
    if (!docsPath) return;
    try {
      await navigator.clipboard.writeText(docsPath);
      setCopiedDocPath(true);
      setTimeout(() => setCopiedDocPath(false), 1800);
    } catch {
      // ignore
    }
  };

  const handleOpenSinglePluginDir = async (plugin: PluginRecord) => {
    setBannerError(null);
    try {
      await apiBridge.openPluginDir(plugin.id);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleToggle = async (plugin: PluginRecord) => {
    setBannerError(null);
    setBannerSuccess(null);
    setBusyId(plugin.id);
    try {
      await onTogglePlugin(plugin.id, !plugin.enabled);
      setBannerSuccess(
        `已${plugin.enabled ? "禁用" : "启用"}插件「${plugin.name}」`
      );
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleCreateSample = async (
    template: "rust-native" | "python-toolbox" | "node-toolbox" | "hybrid-ui"
  ) => {
    setBannerError(null);
    setBannerSuccess(null);
    setCreatingTemplate(template);
    try {
      await onCreateSamplePlugin(template);
      if (template === "hybrid-ui") {
        setSelectedPluginId(null);
        setBannerSuccess(
          "已生成并热加载「开发者便签」混合 UI 插件，可点击卡片「打开」体验！"
        );
      } else if (template === "rust-native") {
        setSelectedPluginId("ext.rust-native");
        setInvokeResult(null);
        setActionInput("");
        setBannerSuccess(
          "已生成 Rust 原生常驻插件脚手架！请先点击卡片上的「编译」，完成后即可体验 0ms 常驻进程池。"
        );
      } else {
        const targetId =
          template === "python-toolbox" ? "ext.python-toolbox" : "ext.node-codec";
        setSelectedPluginId(targetId);
        setInvokeResult(null);
        setActionInput("");
        setBannerSuccess(
          `已生成并热加载 ${
            template === "python-toolbox" ? "Python" : "Node.js"
          } 示例插件，可在右侧运行台直接执行！`
        );
      }
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setCreatingTemplate(null);
    }
  };

  const handleBuildPlugin = async (plugin: PluginRecord) => {
    setBannerError(null);
    setBannerSuccess(null);
    setBuildingId(plugin.id);
    try {
      const msg = await apiBridge.buildPlugin(plugin.id);
      setBannerSuccess(msg);
      setSelectedPluginId(plugin.id);
      if (plugin.actions.length > 0) {
        setSelectedActionId(plugin.actions[0].id);
      }
      setInvokeResult(null);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setBuildingId(null);
    }
  };

  const handleUninstall = async (plugin: PluginRecord) => {
    setBannerError(null);
    setBannerSuccess(null);
    setLastPackagePath(null);
    setBusyId(plugin.id);
    try {
      await onUninstallPlugin(plugin.id);
      if (selectedPluginId === plugin.id) {
        setSelectedPluginId(null);
        setInvokeResult(null);
      }
      if (configModalPluginId === plugin.id) {
        setConfigModalPluginId(null);
      }
      setConfirmUninstallPlugin(null);
      setBannerSuccess(`已卸载插件「${plugin.name}」`);
      if (marketResult) {
        void loadMarketData();
      }
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handlePackagePlugin = async (plugin: PluginRecord) => {
    setBannerError(null);
    setBannerSuccess(null);
    setLastPackagePath(null);
    setPackagingId(plugin.id);
    try {
      const res = await apiBridge.packagePlugin(plugin.id);
      const kb = (res.sizeBytes / 1024).toFixed(1);
      setLastPackagePath(res.outputPath);
      const hashHint = res.sha256 ? ` · SHA-256: ${res.sha256}` : "";
      setBannerSuccess(
        `已将「${plugin.name}」打包为闭源预编译分发包 (${kb} KB)：${res.outputPath}${hashHint}`
      );
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setPackagingId(null);
    }
  };

  const handleInstallMarketPlugin = async (item: MarketPluginItem) => {
    if (!item.resolvedDownloadUrl) {
      setBannerError(`插件「${item.name}」未提供当前操作系统的安装包地址`);
      return;
    }
    setBannerError(null);
    setBannerSuccess(null);
    setLastPackagePath(null);
    setInstallingMarketId(item.id);
    try {
      await apiBridge.installPluginFromUrl(
        item.resolvedDownloadUrl,
        item.resolvedSha256 ?? null
      );
      await onReload();
      await loadMarketData();
      setBannerSuccess(
        item.hasUpdate
          ? `已将插件「${item.name}」更新至 v${item.version}（配置与本地数据已保留）`
          : `已成功安装插件「${item.name}」v${item.version}`
      );
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setInstallingMarketId(null);
    }
  };

  const handleOpenSourcesModal = async () => {
    setBannerError(null);
    try {
      const sources = await apiBridge.listMarketSources();
      setMarketSources(sources);
      setDraftSources(
        sources.length > 0
          ? sources
          : [{ id: "github-official", name: "官方插件仓库", url: "", enabled: true }]
      );
      setShowSourcesModal(true);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleSaveSources = async () => {
    setSavingSources(true);
    setBannerError(null);
    try {
      const saved = await apiBridge.saveMarketSources(draftSources);
      setMarketSources(saved);
      setShowSourcesModal(false);
      setBannerSuccess(`已保存 ${saved.length} 个插件市场源`);
      await loadMarketData();
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingSources(false);
    }
  };

  const handleImportPackage = async () => {
    const trimmed = importTarget.trim();
    if (!trimmed) return;
    setImportingPkg(true);
    setBannerError(null);
    setBannerSuccess(null);
    setLastPackagePath(null);
    try {
      await apiBridge.installPluginFromUrl(trimmed);
      await onReload();
      if (marketResult) {
        void loadMarketData();
      }
      setShowImportModal(false);
      setImportTarget("");
      setBannerSuccess("插件包导入并热加载成功！");
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setImportingPkg(false);
    }
  };

  const handleRunAction = async () => {
    if (!selectedPlugin || !selectedAction) return;
    setRunningAction(true);
    setBannerError(null);
    try {
      const res = await apiBridge.invokePluginAction(
        selectedPlugin.id,
        selectedAction.id,
        actionInput
      );
      setInvokeResult(res);
    } catch (e) {
      setInvokeResult({
        ok: false,
        output: "",
        durationMs: 0,
        stderr: e instanceof Error ? e.message : String(e),
      });
    } finally {
      setRunningAction(false);
    }
  };

  const handleSaveSettings = async () => {
    if (!configModalPlugin) return;
    setSavingSettings(true);
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const saved = await apiBridge.savePluginSettings(
        configModalPlugin.id,
        settingsValues
      );
      setSettingsValues(saved);
      window.dispatchEvent(
        new CustomEvent("devtools:plugin-settings-changed", {
          detail: { pluginId: configModalPlugin.id, settings: saved },
        })
      );
      setBannerSuccess(`已保存「${configModalPlugin.name}」的插件配置`);
      setConfigModalPluginId(null);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingSettings(false);
    }
  };

  const handleResetSettings = async () => {
    if (!configModalPlugin) return;
    setSavingSettings(true);
    setBannerError(null);
    setBannerSuccess(null);
    try {
      const reset = await apiBridge.resetPluginSettings(configModalPlugin.id);
      setSettingsValues(reset);
      window.dispatchEvent(
        new CustomEvent("devtools:plugin-settings-changed", {
          detail: { pluginId: configModalPlugin.id, settings: reset },
        })
      );
      setBannerSuccess(`已恢复「${configModalPlugin.name}」的默认配置`);
    } catch (e) {
      setBannerError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingSettings(false);
    }
  };

  const handleCopyOutput = async () => {
    if (!invokeResult) return;
    const text = invokeResult.output || invokeResult.stderr || "";
    try {
      await navigator.clipboard.writeText(text);
      setCopiedOutput(true);
      setTimeout(() => setCopiedOutput(false), 1500);
    } catch {
      // ignore
    }
  };

  const renderSettingInput = (field: PluginSettingField) => {
    const val = settingsValues[field.key] ?? field.default ?? "";

    if (field.type === "boolean") {
      const checked = Boolean(val);
      return (
        <button
          type="button"
          onClick={() =>
            setSettingsValues((prev) => ({ ...prev, [field.key]: !checked }))
          }
          className={`relative w-9 h-5 rounded-full transition-colors shrink-0 ${
            checked ? "bg-[#1A73F8]" : "bg-[#CBD5E1]"
          }`}
        >
          <span
            className={`absolute top-[2px] left-[2px] w-4 h-4 rounded-full bg-white shadow transition-transform ${
              checked ? "translate-x-4" : "translate-x-0"
            }`}
          />
        </button>
      );
    }

    if (field.type === "select") {
      return (
        <select
          value={String(val)}
          onChange={(e) =>
            setSettingsValues((prev) => ({
              ...prev,
              [field.key]: e.target.value,
            }))
          }
          className="w-full h-8 px-2.5 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white"
        >
          {(field.options ?? []).map((opt) => (
            <option key={opt.value} value={opt.value}>
              {opt.label}
            </option>
          ))}
        </select>
      );
    }

    if (field.type === "textarea") {
      return (
        <textarea
          rows={3}
          value={String(val)}
          placeholder={field.placeholder ?? ""}
          onChange={(e) =>
            setSettingsValues((prev) => ({
              ...prev,
              [field.key]: e.target.value,
            }))
          }
          className="w-full p-2 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] font-mono text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white resize-y"
        />
      );
    }

    if (field.type === "number") {
      return (
        <input
          type="number"
          value={val === "" ? "" : Number(val)}
          min={field.min ?? undefined}
          max={field.max ?? undefined}
          placeholder={field.placeholder ?? ""}
          onChange={(e) => {
            const num = e.target.value === "" ? 0 : Number(e.target.value);
            setSettingsValues((prev) => ({ ...prev, [field.key]: num }));
          }}
          className="w-full h-8 px-2.5 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] font-mono text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white"
        />
      );
    }

    if (field.type === "password") {
      const shown = Boolean(revealedSecrets[field.key]);
      return (
        <div className="relative">
          <input
            type={shown ? "text" : "password"}
            value={String(val)}
            placeholder={field.placeholder ?? ""}
            onChange={(e) =>
              setSettingsValues((prev) => ({
                ...prev,
                [field.key]: e.target.value,
              }))
            }
            className="w-full h-8 pl-2.5 pr-8 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] font-mono text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white"
          />
          <button
            type="button"
            onClick={() =>
              setRevealedSecrets((prev) => ({
                ...prev,
                [field.key]: !shown,
              }))
            }
            className="absolute right-2 top-1/2 -translate-y-1/2 text-[#94A3B8] hover:text-[#475569]"
          >
            {shown ? (
              <EyeOff className="w-3.5 h-3.5" />
            ) : (
              <Eye className="w-3.5 h-3.5" />
            )}
          </button>
        </div>
      );
    }

    return (
      <input
        type="text"
        value={String(val)}
        placeholder={field.placeholder ?? ""}
        onChange={(e) =>
          setSettingsValues((prev) => ({
            ...prev,
            [field.key]: e.target.value,
          }))
        }
        className="w-full h-8 px-2.5 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white"
      />
    );
  };

  return (
    <div className="h-full flex flex-col gap-3.5 overflow-hidden">
      {/* Refined Header */}
      <div
        className="flex flex-wrap items-center justify-between gap-3 pb-3 border-b shrink-0"
        style={{ borderColor: "var(--dt-border)" }}
      >
        <div className="flex items-center gap-3">
          <div
            className="w-9 h-9 rounded-xl text-white flex items-center justify-center shrink-0 shadow-[0_4px_12px_rgba(37,99,235,0.22)]"
            style={{ backgroundColor: "var(--dt-primary)" }}
          >
            <Puzzle className="w-[18px] h-[18px]" />
          </div>
          <div>
            <h1
              className="text-[17px] font-bold leading-tight tracking-tight"
              style={{ color: "var(--dt-text)" }}
            >
              插件中心
            </h1>
            <p className="text-[12px] mt-0.5" style={{ color: "var(--dt-muted)" }}>
              管理已安装插件、浏览双端市场、发布与审核扩展
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={() => setShowImportModal(true)}
            title="从远程下载链接或本地 .dtplugin / .zip 包导入插件"
            className="h-8 px-3 rounded-xl border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
              color: "var(--dt-text)",
            }}
          >
            <Upload className="w-3.5 h-3.5" style={{ color: "var(--dt-primary)" }} />
            <span>导入包</span>
          </button>

          <button
            type="button"
            onClick={() => void handleOpenSourcesModal()}
            title="配置 GitHub / Gitee 或自建插件市场 registry.json"
            className="h-8 px-3 rounded-xl border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
              color: "var(--dt-text)",
            }}
          >
            <Globe className="w-3.5 h-3.5 text-[#7C3AED]" />
            <span>市场源 ({marketSources.length})</span>
          </button>

          <button
            type="button"
            onClick={() => setShowPublisherConfigModal(true)}
            title="配置 GitHub / Gitee 发布仓库与 Token，支持一键发布/更新"
            className="h-8 px-3 rounded-xl border text-[12px] font-medium inline-flex items-center gap-1.5 hover:opacity-85 transition-opacity"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
              color: "var(--dt-text)",
            }}
          >
            <Rocket className="w-3.5 h-3.5 text-[#EA580C]" />
            <span>发布配置 ({publisherTargets.length})</span>
          </button>

          {manageableTargets.length > 0 && (
            <button
              type="button"
              onClick={() => setShowReviewQueueModal(true)}
              title="拉取你有管理权限的 GitHub / Gitee 仓库的待审核插件申请"
              className="h-8 px-3 rounded-xl bg-[#EEF2FF] hover:bg-[#E0E7FF] border border-[#C7D2FE] text-[#4338CA] text-[12px] font-semibold inline-flex items-center gap-1.5 transition-colors"
            >
              <ClipboardCheck className="w-3.5 h-3.5" />
              <span>审核队列</span>
            </button>
          )}

          <button
            type="button"
            onClick={() => void handleOpenDocs()}
            className="h-8 px-3 rounded-xl bg-[#0F172A] hover:bg-[#1E293B] text-white text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
          >
            <BookOpen className="w-3.5 h-3.5" />
            <span>开发文档</span>
          </button>

          <button
            type="button"
            onClick={() => void onOpenPluginsDir()}
            title="打开统一插件目录"
            className="h-8 w-8 rounded-xl border inline-flex items-center justify-center hover:opacity-85 transition-opacity"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
              color: "var(--dt-muted)",
            }}
          >
            <FolderOpen className="w-3.5 h-3.5" />
          </button>

          <button
            type="button"
            disabled={loading}
            onClick={() => void onReload()}
            className="h-8 px-3.5 rounded-xl hover:opacity-95 text-white text-[12px] font-semibold inline-flex items-center gap-1.5 shadow-[0_2px_8px_rgba(37,99,235,0.22)] transition-all disabled:opacity-50"
            style={{ backgroundColor: "var(--dt-primary)" }}
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`}
            />
            <span>热重载</span>
          </button>
        </div>
      </div>

      {/* Feedback Banners */}
      {bannerError && (
        <div className="px-3 py-1.5 rounded-lg bg-[#FEF2F2] border border-[#FECACA] text-[#B91C1C] text-[12px] flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate">{bannerError}</span>
          </div>
          <button
            type="button"
            onClick={() => setBannerError(null)}
            className="text-[#B91C1C]/70 hover:text-[#B91C1C]"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {bannerSuccess && (
        <div className="px-3 py-1.5 rounded-lg bg-[#ECFDF5] border border-[#A7F3D0] text-[#047857] text-[12px] flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate" title={bannerSuccess}>
              {bannerSuccess}
            </span>
            {lastPackagePath && (
              <button
                type="button"
                onClick={() => void apiBridge.openPackagesDir()}
                className="px-2 py-0.5 rounded bg-white border border-[#A7F3D0] text-[#047857] hover:bg-[#D1FAE5] text-[11px] font-medium shrink-0"
              >
                打开打包目录
              </button>
            )}
          </div>
          <button
            type="button"
            onClick={() => {
              setBannerSuccess(null);
              setLastPackagePath(null);
            }}
            className="text-[#047857]/70 hover:text-[#047857]"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Primary Mode Switch (Installed vs Marketplace) + Filters + Search */}
      <div className="flex flex-wrap items-center justify-between gap-2.5 shrink-0">
        <div className="flex flex-wrap items-center gap-2">
          <div
            className="flex items-center gap-1 p-1 rounded-xl border"
            style={{
              backgroundColor: "var(--dt-surface-soft)",
              borderColor: "var(--dt-border)",
            }}
          >
            <button
              type="button"
              onClick={() => setViewMode("installed")}
              className={`h-7 px-3 rounded-lg text-[12px] inline-flex items-center gap-1.5 transition-all ${
                viewMode === "installed"
                  ? "font-semibold shadow-[0_1px_3px_rgba(15,23,42,0.08)]"
                  : "font-medium hover:opacity-85"
              }`}
              style={
                viewMode === "installed"
                  ? {
                      backgroundColor: "var(--dt-surface)",
                      color: "var(--dt-primary)",
                    }
                  : { color: "var(--dt-muted)" }
              }
            >
              <Puzzle className="w-3.5 h-3.5" />
              <span>已安装 ({counts.all})</span>
            </button>
            <button
              type="button"
              onClick={() => setViewMode("market")}
              className={`h-7 px-3 rounded-lg text-[12px] inline-flex items-center gap-1.5 transition-all ${
                viewMode === "market"
                  ? "font-semibold shadow-[0_1px_3px_rgba(15,23,42,0.08)]"
                  : "font-medium hover:opacity-85"
              }`}
              style={
                viewMode === "market"
                  ? {
                      backgroundColor: "var(--dt-surface)",
                      color: "var(--dt-primary)",
                    }
                  : { color: "var(--dt-muted)" }
              }
            >
              <Store className="w-3.5 h-3.5" />
              <span>插件市场</span>
              {marketCounts.updates > 0 && (
                <span className="px-1.5 rounded-full bg-[#F59E0B] text-white text-[10px] font-bold">
                  {marketCounts.updates} 更新
                </span>
              )}
            </button>
          </div>

          {viewMode === "installed" ? (
            <div
              className="flex items-center gap-1 p-1 rounded-xl border"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
              }}
            >
              {(
                [
                  { id: "all", label: "全部", count: counts.all },
                  { id: "builtin", label: "内置", count: counts.builtin },
                  { id: "external", label: "扩展", count: counts.external },
                  { id: "enabled", label: "已启用", count: counts.enabled },
                ] as const
              ).map((tab) => {
                const active = filter === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setFilter(tab.id)}
                    className={`h-7 px-2.5 rounded-lg text-[11.5px] inline-flex items-center gap-1.5 transition-all ${
                      active
                        ? "font-semibold shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
                        : "font-medium hover:opacity-85"
                    }`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-surface)",
                            color: "var(--dt-primary)",
                          }
                        : { color: "var(--dt-muted)" }
                    }
                  >
                    <span>{tab.label}</span>
                    <span
                      className="text-[10.5px] tabular-nums px-1.5 rounded-full"
                      style={
                        active
                          ? {
                              backgroundColor: "var(--dt-primary-soft)",
                              color: "var(--dt-primary)",
                            }
                          : {
                              backgroundColor: "var(--dt-border)",
                              color: "var(--dt-muted)",
                            }
                      }
                    >
                      {tab.count}
                    </span>
                  </button>
                );
              })}
            </div>
          ) : (
            <div
              className="flex items-center gap-1 p-1 rounded-xl border"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
              }}
            >
              {(
                [
                  { id: "all", label: "全部", count: marketCounts.all },
                  { id: "updates", label: "可更新", count: marketCounts.updates },
                  { id: "open", label: "开源", count: marketCounts.open },
                  { id: "closed", label: "闭源预编译", count: marketCounts.closed },
                  { id: "not_installed", label: "未安装", count: marketCounts.notInstalled },
                ] as const
              ).map((tab) => {
                const active = marketFilter === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setMarketFilter(tab.id)}
                    className={`h-7 px-2.5 rounded-lg text-[11.5px] inline-flex items-center gap-1.5 transition-all ${
                      active
                        ? "font-semibold shadow-[0_1px_2px_rgba(15,23,42,0.06)]"
                        : "font-medium hover:opacity-85"
                    }`}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--dt-surface)",
                            color: "var(--dt-primary)",
                          }
                        : { color: "var(--dt-muted)" }
                    }
                  >
                    <span>{tab.label}</span>
                    <span
                      className="text-[10.5px] tabular-nums px-1.5 rounded-full"
                      style={
                        active
                          ? {
                              backgroundColor: "var(--dt-primary-soft)",
                              color: "var(--dt-primary)",
                            }
                          : {
                              backgroundColor: "var(--dt-border)",
                              color: "var(--dt-muted)",
                            }
                      }
                    >
                      {tab.count}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          {viewMode === "market" && (
            <>
              <button
                type="button"
                onClick={() => void handleOpenDocs("market")}
                title="查看插件市场仓库规范目录与 registry.json 标准"
                className="h-8 px-2.5 rounded-xl bg-[#F5F3FF] hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors"
              >
                <BookOpen className="w-3 h-3" />
                <span>自建市场规范</span>
              </button>
              <button
                type="button"
                disabled={marketLoading}
                onClick={() => void loadMarketData()}
                className="h-8 px-2.5 rounded-xl border text-[11.5px] font-medium inline-flex items-center gap-1 hover:opacity-85 transition-opacity disabled:opacity-50"
                style={{
                  backgroundColor: "var(--dt-surface-soft)",
                  borderColor: "var(--dt-border)",
                  color: "var(--dt-text)",
                }}
              >
                <RefreshCw className={`w-3 h-3 ${marketLoading ? "animate-spin" : ""}`} />
                <span>刷新市场</span>
              </button>
            </>
          )}
          <div className="relative w-60">
            <Search
              className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
              style={{ color: "var(--dt-subtle)" }}
            />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={viewMode === "market" ? "搜索市场插件、作者、标签..." : "搜索插件名称、ID、分类或权限..."}
              className="w-full h-8 pl-8 pr-3 rounded-xl border text-[12px] focus:outline-none focus:ring-2 focus:ring-[#2563EB]/20 transition-all"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
                color: "var(--dt-text)",
              }}
            />
          </div>
        </div>
      </div>

      {/* Main Area: Marketplace OR Installed Plugin Grid + Side Drawer */}
      {viewMode === "market" ? (
        <div className="flex-1 min-h-0 overflow-y-auto pr-1 space-y-2.5">
          {(marketResult?.errors?.length ?? 0) > 0 && (
            <div className="p-2.5 rounded-xl bg-[#FFFBEB] border border-[#FDE68A] text-[#92400E] text-[11.5px] space-y-1">
              {marketResult?.errors.map((err, i) => (
                <div key={i} className="flex items-center gap-1.5">
                  <AlertCircle className="w-3.5 h-3.5 shrink-0" />
                  <span>{err}</span>
                </div>
              ))}
            </div>
          )}

          {marketLoading ? (
            <div className="py-16 text-center text-[13px] text-[#64748B]">
              正在从市场源拉取插件索引...
            </div>
          ) : marketSources.length === 0 ? (
            <div className="py-14 px-6 text-center rounded-xl border border-dashed border-[#C5D8F8] bg-[#FAFCFF] max-w-2xl mx-auto mt-4 space-y-3">
              <Store className="w-9 h-9 text-[#1A73F8] mx-auto" />
              <div className="text-[15px] font-bold text-[#1E293B]">
                尚未配置插件市场源
              </div>
              <p className="text-[12px] text-[#64748B] leading-relaxed">
                支持对接独立开源的 GitHub 插件仓库（只需填写仓库的 <code className="px-1.5 py-0.5 rounded bg-white border border-[#E2E8F0] font-mono text-[11px]">registry.json</code> Raw 地址或本地路径），同时兼容开源与闭源预编译 <code className="px-1.5 py-0.5 rounded bg-white border border-[#E2E8F0] font-mono text-[11px]">.dtplugin</code> 分发包。
              </p>
              <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => void handleOpenSourcesModal()}
                  className="h-8 px-4 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12px] font-medium inline-flex items-center gap-1.5"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>配置上游市场地址</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleOpenDocs("market")}
                  className="h-8 px-4 rounded-lg bg-[#F5F3FF] hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[12px] font-medium inline-flex items-center gap-1.5"
                >
                  <BookOpen className="w-3.5 h-3.5" />
                  <span>查看自建市场目录规范</span>
                </button>
                <button
                  type="button"
                  onClick={() => setShowImportModal(true)}
                  className="h-8 px-4 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#334155] text-[12px] font-medium inline-flex items-center gap-1.5"
                >
                  <Upload className="w-3.5 h-3.5" />
                  <span>直接导入 .dtplugin 包</span>
                </button>
              </div>
            </div>
          ) : filteredMarketPlugins.length === 0 ? (
            <div className="py-14 text-center rounded-xl border border-dashed border-[#DCE6F5] bg-[#FAFCFF]">
              <Blocks className="w-7 h-7 text-[#94A3B8] mx-auto mb-1.5" />
              <div className="text-[13px] font-medium text-[#475569]">
                当前筛选条件下暂无市场插件
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3 pb-2">
              {filteredMarketPlugins.map((item) => {
                const CardIcon = resolvePluginIcon(item.icon);
                const isInstalling = installingMarketId === item.id;
                return (
                  <div
                    key={item.id}
                    className="p-4 rounded-2xl border transition-all duration-150 hover:shadow-[0_8px_22px_rgba(15,23,42,0.06)] hover:-translate-y-[1px] flex flex-col justify-between gap-3"
                    style={{
                      backgroundColor: "var(--dt-surface)",
                      borderColor: "var(--dt-border)",
                    }}
                  >
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2.5 min-w-0">
                          <div
                            className="w-9 h-9 rounded-xl flex items-center justify-center shrink-0"
                            style={{
                              backgroundColor: "var(--dt-primary-soft)",
                              color: "var(--dt-primary)",
                            }}
                          >
                            <CardIcon className="w-[18px] h-[18px]" />
                          </div>
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5 min-w-0">
                              <h3
                                className="text-[13.5px] font-bold truncate"
                                style={{ color: "var(--dt-text)" }}
                                title={item.name}
                              >
                                {item.name}
                              </h3>
                              <span
                                className="text-[10.5px] font-mono shrink-0"
                                style={{ color: "var(--dt-subtle)" }}
                              >
                                v{item.version}
                              </span>
                            </div>
                            <div className="flex flex-wrap items-center gap-1 mt-1">
                              {item.openSource ? (
                                <span className="px-1.5 py-[1px] rounded-md text-[10px] font-medium bg-[#ECFDF5] text-[#059669] border border-[#A7F3D0]">
                                  开源
                                </span>
                              ) : (
                                <span className="px-1.5 py-[1px] rounded-md text-[10px] font-medium bg-[#F5F3FF] text-[#6D28D9] border border-[#DDD6FE] inline-flex items-center gap-0.5">
                                  <Lock className="w-2.5 h-2.5" />
                                  <span>闭源预编译</span>
                                </span>
                              )}
                              <span
                                className="px-1.5 py-[1px] rounded-md text-[10px]"
                                style={{
                                  backgroundColor: "var(--dt-surface-soft)",
                                  color: "var(--dt-muted)",
                                }}
                              >
                                {item.sourceName}
                              </span>
                              {!item.supportedOnCurrentOs && (
                                <span className="px-1.5 py-[1px] rounded-md text-[10px] font-semibold bg-[#FEF2F2] text-[#DC2626]">
                                  不支持当前系统
                                </span>
                              )}
                            </div>
                          </div>
                        </div>
                      </div>

                      <p
                        className="text-[12px] mt-2.5 leading-relaxed line-clamp-2 min-h-[36px]"
                        style={{ color: "var(--dt-muted)" }}
                        title={item.description}
                      >
                        {item.description}
                      </p>

                      {item.changelog && (
                        <div
                          className="mt-2 px-2.5 py-1.5 rounded-lg border text-[11px] line-clamp-1"
                          style={{
                            backgroundColor: "var(--dt-surface-soft)",
                            borderColor: "var(--dt-border)",
                            color: "var(--dt-muted)",
                          }}
                          title={item.changelog}
                        >
                          更新说明：{item.changelog}
                        </div>
                      )}

                      <div className="flex items-center justify-between gap-2 mt-2.5">
                        <div className="flex items-center gap-1 flex-wrap">
                          {item.platforms.map((os) => (
                            <span
                              key={os}
                              className="px-1.5 py-[1px] rounded-md text-[10px] border"
                              style={{
                                backgroundColor: "var(--dt-surface-soft)",
                                color: "var(--dt-muted)",
                                borderColor: "var(--dt-border)",
                              }}
                            >
                              {os === "windows" ? "Win" : os === "macos" ? "Mac" : os === "linux" ? "Linux" : os}
                            </span>
                          ))}
                          {(item.repoUrl || item.homepage) && (
                            <a
                              href={item.repoUrl || item.homepage || "#"}
                              target="_blank"
                              rel="noreferrer"
                              title={`访问${item.repoUrl ? "开源仓库" : "插件主页"}：${item.repoUrl || item.homepage}`}
                              className="px-1.5 py-[1px] rounded-md text-[10px] font-medium inline-flex items-center gap-0.5 hover:opacity-85 transition-opacity"
                              style={{
                                backgroundColor: "var(--dt-primary-soft)",
                                color: "var(--dt-primary)",
                              }}
                            >
                              <ArrowUpRight className="w-2.5 h-2.5" />
                              <span>{item.repoUrl ? "源码" : "主页"}</span>
                            </a>
                          )}
                        </div>
                        <span
                          className="text-[10.5px] truncate"
                          style={{ color: "var(--dt-subtle)" }}
                        >
                          by {item.author}
                        </span>
                      </div>
                    </div>

                    <div
                      className="pt-2.5 border-t flex items-center justify-between gap-2"
                      style={{ borderColor: "var(--dt-border)" }}
                    >
                      <span
                        className="text-[11px] truncate"
                        style={{ color: "var(--dt-subtle)" }}
                      >
                        {item.category}
                      </span>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {item.hasUpdate ? (
                          <button
                            type="button"
                            disabled={isInstalling || !item.supportedOnCurrentOs || !item.resolvedDownloadUrl}
                            onClick={() => void handleInstallMarketPlugin(item)}
                            className="h-7 px-3 rounded-lg bg-[#F59E0B] hover:bg-[#D97706] text-white text-[11px] font-semibold inline-flex items-center gap-1 shadow-sm disabled:opacity-50"
                          >
                            <ArrowUpCircle className="w-3.5 h-3.5" />
                            <span>
                              {isInstalling ? "更新中..." : `更新 (${item.installedVersion} → ${item.version})`}
                            </span>
                          </button>
                        ) : item.installedVersion ? (
                          <div className="flex items-center gap-1.5">
                            <span className="h-7 px-2.5 rounded-lg bg-[#ECFDF5] text-[#059669] text-[11px] font-semibold inline-flex items-center gap-1">
                              <Check className="w-3 h-3" />
                              <span>已安装 v{item.installedVersion}</span>
                            </span>
                            <button
                              type="button"
                              disabled={isInstalling || !item.resolvedDownloadUrl}
                              onClick={() => void handleInstallMarketPlugin(item)}
                              title="重新下载覆盖安装"
                              className="h-7 px-2.5 rounded-lg border text-[11px] hover:opacity-85 transition-opacity disabled:opacity-50"
                              style={{
                                backgroundColor: "var(--dt-surface-soft)",
                                borderColor: "var(--dt-border)",
                                color: "var(--dt-muted)",
                              }}
                            >
                              {isInstalling ? "..." : "重装"}
                            </button>
                          </div>
                        ) : (
                          <button
                            type="button"
                            disabled={isInstalling || !item.supportedOnCurrentOs || !item.resolvedDownloadUrl}
                            onClick={() => void handleInstallMarketPlugin(item)}
                            className="h-7 px-3 rounded-lg hover:opacity-95 text-white text-[11px] font-semibold inline-flex items-center gap-1 shadow-[0_2px_6px_rgba(37,99,235,0.22)] transition-opacity disabled:opacity-50"
                            style={{ backgroundColor: "var(--dt-primary)" }}
                          >
                            <Download className="w-3 h-3" />
                            <span>{isInstalling ? "安装中..." : "一键安装"}</span>
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      ) : (
      <div className="flex-1 min-h-0 flex gap-3 overflow-hidden">
        {/* Left: Compact High-Density Plugin Grid */}
        <div className="flex-1 min-w-0 overflow-y-auto pr-1">
          {filteredPlugins.length === 0 ? (
            <div className="py-14 text-center rounded-xl border border-dashed border-[#DCE6F5] bg-[#FAFCFF]">
              <Blocks className="w-7 h-7 text-[#94A3B8] mx-auto mb-1.5" />
              <div className="text-[13px] font-medium text-[#475569]">
                没有匹配的插件
              </div>
              <div className="text-[11.5px] text-[#94A3B8] mt-0.5">
                试试切换筛选条件或清空搜索关键词
              </div>
            </div>
          ) : (
            <div
              className={`grid gap-3 pb-2 ${
                selectedPlugin
                  ? "grid-cols-1 lg:grid-cols-2"
                  : "grid-cols-1 md:grid-cols-2 xl:grid-cols-3"
              }`}
            >
              {filteredPlugins.map((plugin) => {
                const CardIcon = resolvePluginIcon(plugin.icon);
                const isSelected = selectedPluginId === plugin.id;
                const isBusy = busyId === plugin.id;
                const isBuilding = buildingId === plugin.id;
                const hasUi =
                  Boolean(plugin.ui?.entry) ||
                  plugin.id === "devtools.env-manager";
                const hasEntryCmd =
                  Boolean(plugin.entryCommand?.length) ||
                  Boolean(
                    plugin.entryCommands &&
                      Object.keys(plugin.entryCommands).length > 0
                  );
                const hasRpc = hasEntryCmd && plugin.actions.length > 0;
                const hasSettings =
                  (plugin.settingsSchema?.length ?? 0) > 0;
                const isRustPlugin =
                  plugin.id.includes("rust") ||
                  Object.values(plugin.entryCommands ?? {}).some((cmd) =>
                    cmd.some((part) => part.includes("target/release/"))
                  ) ||
                  (plugin.entryCommand ?? []).some((part) =>
                    part.includes("target/release/")
                  );

                const kindBadge = plugin.ui?.entry
                  ? { label: "UI插件", cls: "bg-[#EEF2FF] text-[#4F46E5]" }
                  : plugin.kind === "rpc_tool"
                  ? { label: "RPC", cls: "bg-[#ECFDF5] text-[#059669]" }
                  : { label: "核心", cls: "bg-[#EFF6FF] text-[#2563EB]" };

                const permSummary = plugin.permissions
                  .map((p) => PERMISSION_META[p]?.label ?? p)
                  .join("、");

                return (
                  <div
                    key={plugin.id}
                    className={`p-4 rounded-2xl border transition-all duration-150 flex flex-col justify-between gap-3 ${
                      isSelected
                        ? "shadow-[0_6px_20px_rgba(37,99,235,0.12)]"
                        : plugin.enabled
                        ? "hover:shadow-[0_8px_22px_rgba(15,23,42,0.06)] hover:-translate-y-[1px]"
                        : "opacity-70"
                    }`}
                    style={{
                      backgroundColor: isSelected
                        ? "var(--dt-primary-soft)"
                        : plugin.enabled
                        ? "var(--dt-surface)"
                        : "var(--dt-surface-soft)",
                      borderColor: isSelected
                        ? "var(--dt-primary)"
                        : "var(--dt-border)",
                    }}
                  >
                    {/* Top Row: Icon + Title + Badges + Switch */}
                    <div>
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2.5 min-w-0">
                          <div
                            className={`w-9 h-9 rounded-xl flex items-center justify-center shrink-0 ${
                              plugin.builtin
                                ? ""
                                : "bg-[#ECFDF5] text-[#059669]"
                            }`}
                            style={
                              plugin.builtin
                                ? {
                                    backgroundColor: "var(--dt-primary-soft)",
                                    color: "var(--dt-primary)",
                                  }
                                : undefined
                            }
                          >
                            <CardIcon className="w-[18px] h-[18px]" />
                          </div>
                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5 min-w-0">
                              <h3
                                className="text-[13.5px] font-bold truncate"
                                style={{ color: "var(--dt-text)" }}
                                title={plugin.name}
                              >
                                {plugin.name}
                              </h3>
                              <span
                                className="text-[10.5px] font-mono shrink-0"
                                style={{ color: "var(--dt-subtle)" }}
                              >
                                v{plugin.version}
                              </span>
                            </div>
                            <div className="flex flex-wrap items-center gap-1 mt-1">
                              <span
                                className={`px-1.5 py-[1px] rounded-md text-[10px] font-medium ${kindBadge.cls}`}
                              >
                                {kindBadge.label}
                              </span>
                              {plugin.persistent && (
                                <span
                                  title="常驻子进程池复用长连接，零冷启动"
                                  className="px-1.5 py-[1px] rounded-md text-[10px] font-semibold bg-[#FFF7ED] text-[#C2410C] border border-[#FED7AA] inline-flex items-center gap-0.5"
                                >
                                  <Zap className="w-2.5 h-2.5" />
                                  <span>常驻</span>
                                </span>
                              )}
                              {plugin.openSource === false || plugin.distribution === "precompiled" ? (
                                <span
                                  title="闭源预编译分发包，无需源码与本机编译器"
                                  className="px-1.5 py-[1px] rounded-md text-[10px] font-medium bg-[#F5F3FF] text-[#6D28D9] border border-[#DDD6FE] inline-flex items-center gap-0.5"
                                >
                                  <Lock className="w-2.5 h-2.5" />
                                  <span>闭源预编译</span>
                                </span>
                              ) : null}
                              {plugin.supportedOnCurrentOs === false && (
                                <span className="px-1.5 py-[1px] rounded-md text-[10px] font-semibold bg-[#FEF2F2] text-[#DC2626]">
                                  不支持当前系统
                                </span>
                              )}
                            </div>
                          </div>
                        </div>

                        {/* Compact Toggle Switch */}
                        <button
                          type="button"
                          disabled={
                            isBusy || plugin.supportedOnCurrentOs === false
                          }
                          onClick={() => void handleToggle(plugin)}
                          title={
                            plugin.supportedOnCurrentOs === false
                              ? `仅支持 ${(plugin.platforms ?? []).join(", ")}`
                              : plugin.enabled
                              ? "禁用插件"
                              : "启用插件"
                          }
                          className={`relative w-9 h-5 rounded-full transition-colors shrink-0 mt-0.5 ${
                            isBusy || plugin.supportedOnCurrentOs === false
                              ? "opacity-40 cursor-not-allowed"
                              : "cursor-pointer"
                          }`}
                          style={{
                            backgroundColor: plugin.enabled
                              ? "var(--dt-primary)"
                              : "var(--dt-border-strong)",
                          }}
                        >
                          <span
                            className={`absolute top-[2px] left-[2px] w-4 h-4 rounded-full bg-white shadow transition-transform ${
                              plugin.enabled
                                ? "translate-x-4"
                                : "translate-x-0"
                            }`}
                          />
                        </button>
                      </div>

                      {/* 2-line Clamped Description */}
                      <p
                        className="text-[12px] mt-2.5 leading-relaxed line-clamp-2 min-h-[36px]"
                        style={{ color: "var(--dt-muted)" }}
                        title={plugin.description}
                      >
                        {plugin.description}
                      </p>

                      {/* Compact Meta Row: OS + Permissions Count */}
                      <div className="flex items-center justify-between gap-2 mt-2.5">
                        <div className="flex items-center gap-1 flex-wrap">
                          {(plugin.platforms && plugin.platforms.length > 0
                            ? plugin.platforms
                            : ["windows", "macos", "linux"]
                          ).map((os) => {
                            const isCurrent =
                              os === "*" ||
                              (plugin.currentOs &&
                                os.toLowerCase() ===
                                  plugin.currentOs.toLowerCase());
                            const shortOs =
                              os === "windows"
                                ? "Win"
                                : os === "macos"
                                ? "Mac"
                                : os === "linux"
                                ? "Linux"
                                : PLATFORM_LABELS[os] ?? os;
                            return (
                              <span
                                key={os}
                                className={`px-1.5 py-[1px] rounded-md text-[10px] font-medium border ${
                                  isCurrent
                                    ? "bg-[#ECFDF5] text-[#059669] border-[#A7F3D0]"
                                    : ""
                                }`}
                                style={
                                  isCurrent
                                    ? undefined
                                    : {
                                        backgroundColor: "var(--dt-surface-soft)",
                                        color: "var(--dt-subtle)",
                                        borderColor: "var(--dt-border)",
                                      }
                                }
                              >
                                {shortOs}
                              </span>
                            );
                          })}
                        </div>

                        {plugin.permissions.length > 0 && (
                          <span
                            title={`已声明权限：${permSummary}`}
                            className="inline-flex items-center gap-1 text-[10.5px] border px-1.5 py-[1px] rounded-md shrink-0 cursor-help"
                            style={{
                              backgroundColor: "var(--dt-surface-soft)",
                              borderColor: "var(--dt-border)",
                              color: "var(--dt-muted)",
                            }}
                          >
                            <Shield className="w-2.5 h-2.5" style={{ color: "var(--dt-subtle)" }} />
                            <span>{plugin.permissions.length} 项权限</span>
                          </span>
                        )}
                      </div>
                    </div>

                    {/* Clean Two-Zone Footer */}
                    <div
                      className="pt-2.5 border-t space-y-2"
                      style={{ borderColor: "var(--dt-border)" }}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span
                          className="text-[11px] font-medium truncate"
                          style={{ color: "var(--dt-subtle)" }}
                        >
                          {plugin.category} · {plugin.builtin ? "内置" : "扩展"}
                        </span>
                        <div className="flex items-center gap-0.5 shrink-0">
                          {(plugin.repoUrl || plugin.homepage) && (
                            <a
                              href={plugin.repoUrl || plugin.homepage || "#"}
                              target="_blank"
                              rel="noreferrer"
                              title={`访问${plugin.repoUrl ? "开源仓库" : "插件主页"}：${plugin.repoUrl || plugin.homepage}`}
                              className="h-6 w-6 rounded-md hover:bg-[#EBF3FF] text-[#94A3B8] hover:text-[#1A73F8] inline-flex items-center justify-center transition-colors"
                            >
                              <ArrowUpRight className="w-3.5 h-3.5" />
                            </a>
                          )}

                          {plugin.pluginDir && (
                            <button
                              type="button"
                              disabled={packagingId === plugin.id || isBusy}
                              onClick={() => void handlePackagePlugin(plugin)}
                              title="打包为闭源预编译 .dtplugin 分发包"
                              className="h-6 w-6 rounded-md hover:bg-[#F5F3FF] text-[#94A3B8] hover:text-[#6D28D9] inline-flex items-center justify-center transition-colors disabled:opacity-40"
                            >
                              <Package className={`w-3.5 h-3.5 ${packagingId === plugin.id ? "animate-pulse" : ""}`} />
                            </button>
                          )}

                          {plugin.pluginDir && (
                            <button
                              type="button"
                              onClick={() => void handleOpenSinglePluginDir(plugin)}
                              title={`打开插件目录：${plugin.pluginDir}`}
                              className="h-6 w-6 rounded-md hover:bg-[#F1F5F9] text-[#94A3B8] hover:text-[#334155] inline-flex items-center justify-center transition-colors"
                            >
                              <FolderOpen className="w-3.5 h-3.5" />
                            </button>
                          )}

                          <button
                            type="button"
                            onClick={() => setConfirmUninstallPlugin(plugin)}
                            title="卸载此插件"
                            className="h-6 w-6 rounded-md hover:bg-[#FEF2F2] text-[#94A3B8] hover:text-[#DC2626] inline-flex items-center justify-center transition-colors"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-1.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          {hasUi && plugin.enabled && (
                            <button
                              type="button"
                              onClick={() => onOpenUiPlugin(plugin.id)}
                              className="h-7 px-3 rounded-lg text-[11.5px] font-semibold inline-flex items-center gap-1 hover:opacity-90 transition-opacity shadow-[0_2px_6px_rgba(37,99,235,0.16)]"
                              style={{
                                backgroundColor: "var(--dt-primary)",
                                color: "#FFFFFF",
                              }}
                            >
                              <span>打开</span>
                              <ArrowUpRight className="w-3 h-3" />
                            </button>
                          )}

                          <button
                            type="button"
                            onClick={() => setConfigModalPluginId(plugin.id)}
                            title={
                              hasSettings
                                ? `打开插件配置弹窗（${plugin.settingsSchema?.length} 项可配置）`
                                : "查看插件配置信息"
                            }
                            className="h-7 px-2.5 rounded-lg border text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors hover:opacity-85"
                            style={{
                              backgroundColor: "var(--dt-surface-soft)",
                              borderColor: "var(--dt-border)",
                              color: hasSettings
                                ? "var(--dt-text)"
                                : "var(--dt-muted)",
                            }}
                          >
                            <SlidersHorizontal className="w-3 h-3" />
                            <span>配置</span>
                          </button>

                          {isRustPlugin && (
                            <button
                              type="button"
                              disabled={isBuilding || isBusy}
                              onClick={() => void handleBuildPlugin(plugin)}
                              title="执行 cargo build --release 编译原生二进制"
                              className="h-7 px-2.5 rounded-lg bg-[#FFF7ED] hover:bg-[#FFEDD5] border border-[#FDBA74] text-[#C2410C] text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-50"
                            >
                              <Hammer
                                className={`w-3 h-3 ${
                                  isBuilding ? "animate-bounce" : ""
                                }`}
                              />
                              <span>{isBuilding ? "编译中" : "编译"}</span>
                            </button>
                          )}

                          {hasRpc && (
                            <button
                              type="button"
                              disabled={!plugin.enabled}
                              onClick={() => {
                                setSelectedPluginId(plugin.id);
                                setSelectedActionId(plugin.actions[0]?.id ?? "");
                                setInvokeResult(null);
                              }}
                              className={`h-7 px-2.5 rounded-lg text-[11.5px] font-medium inline-flex items-center gap-1 transition-colors disabled:opacity-40 ${
                                isSelected
                                  ? "bg-[#059669] text-white"
                                  : "bg-[#ECFDF5] hover:bg-[#D1FAE5] text-[#059669]"
                              }`}
                            >
                              <Play className="w-3 h-3" />
                              <span>运行</span>
                            </button>
                          )}
                        </div>

                        {plugin.pluginDir &&
                          (isMarketAdmin ? (
                            <button
                              type="button"
                              disabled={isBusy}
                              onClick={() => setPublishingPlugin(plugin)}
                              title="你当前是市场管理员，可直接发布/更新到已配置的 GitHub / Gitee 仓库"
                              className="h-7 px-2.5 rounded-lg bg-[#FFF7ED] hover:bg-[#FFEDD5] border border-[#FED7AA] text-[#C2410C] text-[11.5px] font-semibold inline-flex items-center gap-1 transition-colors disabled:opacity-40 shrink-0"
                            >
                              <Rocket className="w-3 h-3" />
                              <span>发布</span>
                            </button>
                          ) : (
                            <button
                              type="button"
                              disabled={isBusy}
                              onClick={() => setSubmittingPlugin(plugin)}
                              title="向官方或第三方市场提交发布审核申请"
                              className="h-7 px-2.5 rounded-lg bg-[#ECFDF5] hover:bg-[#D1FAE5] border border-[#A7F3D0] text-[#059669] text-[11.5px] font-semibold inline-flex items-center gap-1 transition-colors disabled:opacity-40 shrink-0"
                            >
                              <Send className="w-3 h-3" />
                              <span>申请上架</span>
                            </button>
                          ))}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Right Contextual Drawer: RPC Runner */}
        {selectedPlugin && (
          <div
            className="w-[380px] xl:w-[420px] shrink-0 rounded-2xl border flex flex-col overflow-hidden shadow-[0_8px_24px_rgba(15,23,42,0.06)]"
            style={{
              backgroundColor: "var(--dt-surface)",
              borderColor: "var(--dt-border)",
            }}
          >
            {/* Drawer Header */}
            <div
              className="px-4 py-3 border-b flex items-center justify-between gap-2 shrink-0"
              style={{
                backgroundColor: "var(--dt-surface-soft)",
                borderColor: "var(--dt-border)",
              }}
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <Terminal className="w-3.5 h-3.5 text-[#059669] shrink-0" />
                  <h3
                    className="text-[13.5px] font-bold truncate"
                    style={{ color: "var(--dt-text)" }}
                  >
                    {selectedPlugin.name}
                  </h3>
                </div>
                <div
                  className="text-[10.5px] font-mono truncate mt-0.5"
                  style={{ color: "var(--dt-muted)" }}
                >
                  {selectedPlugin.id}
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  setSelectedPluginId(null);
                  setInvokeResult(null);
                }}
                className="w-7 h-7 rounded-lg hover:bg-black/5 flex items-center justify-center transition-colors"
                style={{ color: "var(--dt-muted)" }}
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>

            {/* RPC Runner Panel */}
            <div className="flex-1 min-h-0 flex flex-col p-3.5 gap-3 overflow-y-auto">
                <div>
                  <label className="block text-[11.5px] font-semibold text-[#475569] mb-1.5">
                    选择指令 (Action)
                  </label>
                  <div className="flex flex-wrap gap-1.5">
                    {selectedPlugin.actions.map((act) => {
                      const active = selectedAction?.id === act.id;
                      return (
                        <button
                          key={act.id}
                          type="button"
                          onClick={() => {
                            setSelectedActionId(act.id);
                            setInvokeResult(null);
                          }}
                          className={`px-2.5 py-1 rounded-lg text-[11.5px] font-medium border transition-colors ${
                            active
                              ? "bg-[#EBF3FF] border-[#1A73F8] text-[#1A73F8]"
                              : "bg-[#F8FAFC] border-[#E2E8F0] text-[#475569] hover:border-[#CBD5E1]"
                          }`}
                        >
                          {act.name}
                        </button>
                      );
                    })}
                  </div>
                  {selectedAction && (
                    <p className="text-[11px] text-[#64748B] mt-1.5">
                      {selectedAction.description}
                    </p>
                  )}
                </div>

                <div>
                  <label className="block text-[11.5px] font-semibold text-[#475569] mb-1">
                    输入参数 (params.input)
                  </label>
                  <textarea
                    rows={4}
                    value={actionInput}
                    onChange={(e) => setActionInput(e.target.value)}
                    placeholder={
                      selectedAction?.inputPlaceholder || "输入文本或 JSON..."
                    }
                    className="w-full p-2.5 rounded-lg bg-[#F8FAFC] border border-[#DCE6F5] text-[12px] font-mono text-[#1E293B] focus:outline-none focus:border-[#1A73F8] focus:bg-white resize-y"
                  />
                </div>

                <button
                  type="button"
                  disabled={runningAction || !selectedAction}
                  onClick={() => void handleRunAction()}
                  className="h-8 rounded-lg bg-[#1A73F8] hover:bg-[#1565D8] text-white text-[12.5px] font-medium inline-flex items-center justify-center gap-1.5 transition-colors disabled:opacity-50 shrink-0"
                >
                  <Play className="w-3.5 h-3.5" />
                  <span>{runningAction ? "执行中..." : "执行指令"}</span>
                </button>

                {invokeResult && (
                  <div className="flex-1 min-h-[140px] flex flex-col rounded-lg border border-[#E2E8F0] overflow-hidden bg-[#0F172A]">
                    <div className="px-2.5 py-1.5 bg-[#1E293B] flex items-center justify-between text-[11px]">
                      <div className="flex items-center gap-2">
                        <span
                          className={`font-semibold ${
                            invokeResult.ok
                              ? "text-[#34D399]"
                              : "text-[#F87171]"
                          }`}
                        >
                          {invokeResult.ok ? "执行成功" : "执行失败"}
                        </span>
                        <span className="text-[#94A3B8] inline-flex items-center gap-0.5 tabular-nums">
                          <Clock className="w-3 h-3" />
                          {invokeResult.durationMs} ms
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={() => void handleCopyOutput()}
                        className="text-[#94A3B8] hover:text-white inline-flex items-center gap-1"
                      >
                        {copiedOutput ? (
                          <Check className="w-3 h-3 text-[#34D399]" />
                        ) : (
                          <Copy className="w-3 h-3" />
                        )}
                        <span>{copiedOutput ? "已复制" : "复制"}</span>
                      </button>
                    </div>
                    <pre className="p-2.5 text-[11.5px] font-mono text-[#E2E8F0] overflow-auto flex-1 whitespace-pre-wrap break-all">
                      {formatOutputText(
                        invokeResult.output || invokeResult.stderr || "(无输出)"
                      )}
                    </pre>
                  </div>
                )}
              </div>
          </div>
        )}
      </div>
      )}

      {/* Market Sources Manager Modal */}
      {showSourcesModal && (
        <div
          className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
          onClick={(e) => {
            if (e.target === e.currentTarget) setShowSourcesModal(false);
          }}
        >
          <div className="w-full max-w-2xl bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] overflow-hidden">
            <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#F5F3FF] via-white to-[#F8FAFF] flex items-center justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#6D28D9] to-[#7C3AED] text-white flex items-center justify-center shrink-0 shadow-sm">
                  <Globe className="w-[18px] h-[18px]" />
                </div>
                <div className="min-w-0">
                  <h2 className="text-[15px] font-bold text-[#0F172A] truncate">
                    插件市场源管理
                  </h2>
                  <p className="text-[11.5px] text-[#64748B] mt-0.5 truncate">
                    支持 GitHub / Gitee / 自建静态服务器或本机 registry.json
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setShowSourcesModal(false)}
                className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] flex items-center justify-center transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-6 space-y-3.5 max-h-[60vh] overflow-y-auto bg-[#F8FAFD]">
              <div className="p-3.5 rounded-xl bg-[#F5F3FF] border border-[#DDD6FE] flex flex-wrap items-center justify-between gap-2">
                <p className="text-[12px] text-[#5B21B6] leading-relaxed flex-1 min-w-[240px]">
                  填写上游仓库的 <code className="px-1 py-0.5 rounded bg-white font-mono text-[11px]">registry.json</code> 地址即可接入，支持自由启用、停用或删除。
                </p>
                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    type="button"
                    onClick={() => {
                      setShowSourcesModal(false);
                      void handleOpenDocs("market");
                    }}
                    className="h-7 px-2.5 rounded-lg bg-[#6D28D9] hover:bg-[#5B21B6] text-white text-[11.5px] font-medium inline-flex items-center gap-1"
                  >
                    <BookOpen className="w-3 h-3" />
                    <span>市场规范</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleCopyRegistryTemplate()}
                    className="h-7 px-2.5 rounded-lg bg-white hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[11.5px] font-medium inline-flex items-center gap-1"
                  >
                    {copiedRegistryTpl ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                    <span>{copiedRegistryTpl ? "已复制" : "复制模板"}</span>
                  </button>
                </div>
              </div>
              {draftSources.map((src, idx) => (
                <div key={idx} className="p-3.5 rounded-xl bg-white border border-[#DCE6F5] shadow-[0_1px_4px_rgba(15,23,42,0.025)] space-y-2">
                  <div className="flex items-center gap-2">
                    <input
                      value={src.name}
                      onChange={(e) =>
                        setDraftSources((prev) =>
                          prev.map((item, i) => (i === idx ? { ...item, name: e.target.value } : item))
                        )
                      }
                      placeholder="市场源名称（如 官方市场 / 团队内部市场）"
                      className="flex-1 h-8 px-3 rounded-lg bg-[#FAFCFF] border border-[#DCE6F5] text-[12.5px] font-medium text-[#0F172A] focus:outline-none focus:border-[#2563EB] focus:bg-white"
                    />
                    <button
                      type="button"
                      onClick={() =>
                        setDraftSources((prev) =>
                          prev.map((item, i) => (i === idx ? { ...item, enabled: !item.enabled } : item))
                        )
                      }
                      className={`h-7 px-2.5 rounded-full text-[11px] font-semibold inline-flex items-center gap-1 shrink-0 transition-colors ${
                        src.enabled
                          ? "bg-[#ECFDF5] text-[#059669] border border-[#A7F3D0]"
                          : "bg-[#F1F5F9] text-[#64748B] border border-[#CBD5E1]"
                      }`}
                    >
                      <span className={`w-1.5 h-1.5 rounded-full ${src.enabled ? "bg-[#059669]" : "bg-[#94A3B8]"}`} />
                      {src.enabled ? "已启用" : "已停用"}
                    </button>
                    <button
                      type="button"
                      onClick={() => setConfirmDeleteSourceIdx(idx)}
                      title="删除此市场源"
                      className="h-7 w-7 rounded-lg hover:bg-[#FEE2E2] text-[#94A3B8] hover:text-[#DC2626] flex items-center justify-center transition-colors"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <input
                    value={src.url}
                    onChange={(e) =>
                      setDraftSources((prev) =>
                        prev.map((item, i) => (i === idx ? { ...item, url: e.target.value } : item))
                      )
                    }
                    placeholder="https://.../registry.json 或本机绝对路径"
                    className="w-full h-8 px-3 rounded-lg bg-[#FAFCFF] border border-[#DCE6F5] text-[12px] font-mono text-[#475569] focus:outline-none focus:border-[#2563EB] focus:bg-white"
                  />
                </div>
              ))}
              <button
                type="button"
                onClick={() =>
                  setDraftSources((prev) => [
                    ...prev,
                    { id: `source-${Date.now()}`, name: "", url: "", enabled: true },
                  ])
                }
                className="h-8 px-3.5 rounded-xl bg-white hover:bg-[#F1F5F9] border border-dashed border-[#CBD5E1] text-[#334155] text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>新增市场源</span>
              </button>
            </div>
            <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setShowSourcesModal(false)}
                className="h-8 px-4 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#475569] text-[12.5px] font-medium"
              >
                取消
              </button>
              <button
                type="button"
                disabled={savingSources}
                onClick={() => void handleSaveSources()}
                className="h-8 px-4 rounded-lg bg-[#2563EB] hover:bg-[#1D4ED8] text-white text-[12.5px] font-semibold shadow-[0_2px_8px_rgba(37,99,235,0.25)] disabled:opacity-50"
              >
                {savingSources ? "保存中..." : "保存并刷新市场"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Import .dtplugin / .zip Package Modal */}
      {showImportModal && (
        <div
          className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
          onClick={(e) => {
            if (e.target === e.currentTarget) setShowImportModal(false);
          }}
        >
          <div className="w-full max-w-lg bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] overflow-hidden">
            <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#EFF6FF] via-white to-[#F8FAFF] flex items-center justify-between gap-3">
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#2563EB] to-[#3B82F6] text-white flex items-center justify-center shrink-0 shadow-sm">
                  <Upload className="w-[18px] h-[18px]" />
                </div>
                <div className="min-w-0">
                  <h2 className="text-[15px] font-bold text-[#0F172A]">
                    导入插件包
                  </h2>
                  <p className="text-[11.5px] text-[#64748B] mt-0.5">
                    支持开源与闭源预编译 .dtplugin / .zip 安装包
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setShowImportModal(false)}
                className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] flex items-center justify-center transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <div className="p-6 space-y-3 bg-[#F8FAFD]">
              <p className="text-[12px] text-[#64748B] leading-relaxed">
                输入远程 <code className="px-1 py-0.5 rounded bg-white border border-[#E2E8F0] font-mono text-[11px]">.dtplugin</code> / <code className="px-1 py-0.5 rounded bg-white border border-[#E2E8F0] font-mono text-[11px]">.zip</code> 下载直链，或本机离线包绝对路径。同 ID 插件会自动执行回滚式原子更新并保留全部配置与存储。
              </p>
              <input
                value={importTarget}
                onChange={(e) => setImportTarget(e.target.value)}
                placeholder="输入远程直链或本机绝对路径..."
                className="w-full h-9 px-3.5 rounded-xl bg-white border border-[#DCE6F5] text-[12.5px] font-mono text-[#0F172A] focus:outline-none focus:border-[#2563EB] focus:ring-2 focus:ring-[#2563EB]/15"
              />
            </div>
            <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setShowImportModal(false)}
                className="h-8 px-4 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#475569] text-[12.5px] font-medium"
              >
                取消
              </button>
              <button
                type="button"
                disabled={importingPkg || !importTarget.trim()}
                onClick={() => void handleImportPackage()}
                className="h-8 px-4 rounded-lg bg-[#2563EB] hover:bg-[#1D4ED8] text-white text-[12.5px] font-semibold shadow-[0_2px_8px_rgba(37,99,235,0.25)] disabled:opacity-50"
              >
                {importingPkg ? "下载并安装中..." : "立即安装 / 更新"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Built-in Developer Documentation Modal */}
      {showDocsModal && (
        <div
          className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
          onClick={(e) => {
            if (e.target === e.currentTarget) setShowDocsModal(false);
          }}
        >
          <div className="w-full max-w-6xl h-[88vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.22)] flex flex-col overflow-hidden">
            {/* Modal Header */}
            <div className="px-5 py-3.5 border-b border-[#E5ECF6] bg-gradient-to-r from-[#F8FAFF] via-white to-[#F8FAFF] flex flex-wrap items-center justify-between gap-3 shrink-0">
              <div className="flex items-center gap-3 min-w-0">
                <div
                  className={`w-9 h-9 rounded-xl text-white flex items-center justify-center shrink-0 shadow-sm transition-colors ${
                    activeDocTab === "market" ? "bg-[#6D28D9]" : "bg-[#0F172A]"
                  }`}
                >
                  {activeDocTab === "market" ? (
                    <Store className="w-4 h-4" />
                  ) : (
                    <BookOpen className="w-4 h-4" />
                  )}
                </div>
                <div className="min-w-0">
                  <div className="inline-flex items-center gap-1 bg-[#EEF2F7] p-0.5 rounded-xl border border-[#E2E8F0]">
                    <button
                      type="button"
                      onClick={() => void handleOpenDocs("dev")}
                      className={`h-7 px-3 rounded-lg text-[12px] transition-all ${
                        activeDocTab === "dev"
                          ? "bg-white text-[#0F172A] font-semibold shadow-sm"
                          : "text-[#64748B] hover:text-[#1E293B] font-medium"
                      }`}
                    >
                      插件开发手册
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleOpenDocs("market")}
                      className={`h-7 px-3 rounded-lg text-[12px] transition-all ${
                        activeDocTab === "market"
                          ? "bg-white text-[#6D28D9] font-semibold shadow-sm"
                          : "text-[#64748B] hover:text-[#1E293B] font-medium"
                      }`}
                    >
                      自建市场与仓库规范
                    </button>
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                {activeDocTab === "market" && (
                  <button
                    type="button"
                    onClick={() => void handleCopyRegistryTemplate()}
                    className="h-8 px-3 rounded-lg bg-[#F5F3FF] hover:bg-[#EDE9FE] border border-[#DDD6FE] text-[#6D28D9] text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
                  >
                    {copiedRegistryTpl ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                    <span>{copiedRegistryTpl ? "已复制模板" : "复制 registry.json"}</span>
                  </button>
                )}
                {docsPath && (
                  <button
                    type="button"
                    onClick={() => void handleCopyDocPath()}
                    title="复制 Markdown 文档路径，可直接发给 AI Agent 开发插件或搭建市场"
                    className="h-8 px-3 rounded-lg bg-[#EBF3FF] hover:bg-[#DCEBFF] border border-[#BFDBFE]/60 text-[#1A73F8] text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
                  >
                    {copiedDocPath ? (
                      <>
                        <Check className="w-3.5 h-3.5" />
                        <span>已复制路径</span>
                      </>
                    ) : (
                      <>
                        <Copy className="w-3.5 h-3.5" />
                        <span>复制路径喂给 Agent</span>
                      </>
                    )}
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void handleOpenDocsDir()}
                  className="h-8 px-3 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#E2E8F0] text-[#475569] text-[12px] font-medium inline-flex items-center gap-1.5 transition-colors"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  <span>打开目录</span>
                </button>
                <button
                  type="button"
                  onClick={() => setShowDocsModal(false)}
                  aria-label="关闭文档弹窗"
                  className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] hover:text-[#0F172A] flex items-center justify-center transition-colors ml-0.5"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>

            {/* Modal Body: Left TOC + Right Content */}
            <div className="flex-1 min-h-0 flex overflow-hidden">
              <aside className="w-64 shrink-0 border-r border-[#EDF2FA] bg-[#F8FAFD] flex flex-col overflow-hidden">
                <div className="px-4 pt-4 pb-2 flex items-center justify-between">
                  <span className="text-[11px] font-semibold text-[#64748B] tracking-wide">
                    章节目录
                  </span>
                  <span className="text-[10.5px] font-mono text-[#94A3B8]">
                    {docSections.length > 0
                      ? `${activeDocSectionIdx + 1} / ${docSections.length}`
                      : "0"}
                  </span>
                </div>
                <nav className="flex-1 overflow-y-auto px-2.5 pb-4 space-y-0.5">
                  {docSections.map((sec, idx) => {
                    const active = activeDocSectionIdx === idx;
                    const accentBar =
                      activeDocTab === "market"
                        ? "bg-[#F5F3FF] text-[#6D28D9] border-[#6D28D9]"
                        : "bg-[#EBF3FF] text-[#1A73F8] border-[#1A73F8]";
                    return (
                      <button
                        key={sec.id}
                        type="button"
                        onClick={() => setActiveDocSectionIdx(idx)}
                        className={`w-full text-left px-3 py-2 rounded-lg text-[12.5px] leading-snug border-l-2 transition-all ${
                          active
                            ? `${accentBar} font-semibold shadow-[0_1px_2px_rgba(15,23,42,0.03)]`
                            : "border-transparent text-[#475569] hover:bg-[#EEF2F7] hover:text-[#0F172A]"
                        }`}
                      >
                        {sec.title}
                      </button>
                    );
                  })}
                </nav>
                <div className="px-3.5 py-2.5 border-t border-[#EDF2FA] bg-white/70">
                  <div
                    className="text-[10.5px] text-[#94A3B8] font-mono truncate"
                    title={docsPath}
                  >
                    {docsPath || "%LOCALAPPDATA%/DevTools/docs/"}
                  </div>
                </div>
              </aside>

              <main className="flex-1 min-w-0 overflow-y-auto bg-white">
                <div className="max-w-[820px] mx-auto px-8 py-7">
                  {docsLoading ? (
                    <div className="py-24 text-center space-y-2 text-[#64748B]">
                      <RefreshCw className="w-5 h-5 animate-spin mx-auto text-[#1A73F8]" />
                      <div className="text-[13px]">正在加载文档内容...</div>
                    </div>
                  ) : docSections[activeDocSectionIdx] ? (
                    <>
                      <MarkdownBlock
                        text={docSections[activeDocSectionIdx].content}
                      />
                      {docSections.length > 1 && (
                        <div className="mt-10 pt-5 border-t border-[#EDF2FA] flex items-center justify-between gap-3">
                          <button
                            type="button"
                            disabled={activeDocSectionIdx === 0}
                            onClick={() =>
                              setActiveDocSectionIdx((i) => Math.max(0, i - 1))
                            }
                            className="px-3.5 py-2 rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] hover:bg-[#F1F5F9] text-[12px] text-[#334155] font-medium disabled:opacity-40 disabled:cursor-not-allowed transition-colors truncate max-w-[46%]"
                          >
                            {activeDocSectionIdx > 0
                              ? `← ${docSections[activeDocSectionIdx - 1].title}`
                              : "已是第一章"}
                          </button>
                          <button
                            type="button"
                            disabled={activeDocSectionIdx >= docSections.length - 1}
                            onClick={() =>
                              setActiveDocSectionIdx((i) =>
                                Math.min(docSections.length - 1, i + 1)
                              )
                            }
                            className="px-3.5 py-2 rounded-xl border border-[#DCE6F5] bg-[#F8FAFF] hover:bg-[#EBF3FF] text-[12px] text-[#1A73F8] font-medium disabled:opacity-40 disabled:cursor-not-allowed transition-colors truncate max-w-[46%]"
                          >
                            {activeDocSectionIdx < docSections.length - 1
                              ? `${docSections[activeDocSectionIdx + 1].title} →`
                              : "已是最后一章"}
                          </button>
                        </div>
                      )}
                    </>
                  ) : (
                    <MarkdownBlock text={docsContent} />
                  )}
                </div>
              </main>
            </div>
          </div>
        </div>
      )}

      <PublisherConfigModal
        open={showPublisherConfigModal}
        onClose={() => setShowPublisherConfigModal(false)}
        onSaved={(cfg) => {
          setPublisherTargets(cfg.targets || []);
          refreshManageableTargets();
          setBannerSuccess(`已保存发布仓库配置（共 ${cfg.targets?.length || 0} 个目标）`);
        }}
        onAddMarketSource={handleAddMarketSourceQuick}
      />

      <PublishPluginModal
        plugin={publishingPlugin}
        targets={publisherTargets}
        onClose={() => setPublishingPlugin(null)}
        onOpenConfig={() => setShowPublisherConfigModal(true)}
        onAddMarketSource={handleAddMarketSourceQuick}
      />

      <SubmitPluginModal
        plugin={submittingPlugin}
        targets={publisherTargets}
        onClose={() => setSubmittingPlugin(null)}
      />

      <ReviewQueueModal
        open={showReviewQueueModal}
        targets={manageableTargets}
        onClose={() => setShowReviewQueueModal(false)}
        onReloadPlugins={onReload}
      />

      {/* Plugin Settings Modal */}
      {configModalPlugin && (
        <div
          className="fixed inset-0 z-50 bg-[#0F172A]/45 backdrop-blur-[3px] flex items-center justify-center p-5"
          onClick={(e) => {
            if (e.target === e.currentTarget && !savingSettings) {
              setConfigModalPluginId(null);
            }
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            className="w-full max-w-xl max-h-[85vh] bg-white rounded-2xl border border-[#DCE6F5] shadow-[0_24px_64px_rgba(15,23,42,0.24)] flex flex-col overflow-hidden"
          >
            {/* Modal Header */}
            <div className="px-6 py-4 border-b border-[#E5ECF6] bg-gradient-to-r from-[#EFF6FF] via-white to-[#F8FAFF] flex items-center justify-between gap-3 shrink-0">
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-[#2563EB] to-[#3B82F6] text-white flex items-center justify-center shrink-0 shadow-sm">
                  <SlidersHorizontal className="w-[18px] h-[18px]" />
                </div>
                <div className="min-w-0">
                  <h3 className="text-[15px] font-bold text-[#0F172A] truncate">
                    插件配置：{configModalPlugin.name}
                  </h3>
                  <p className="text-[11.5px] text-[#64748B] font-mono truncate mt-0.5">
                    {configModalPlugin.id} · v{configModalPlugin.version}
                  </p>
                </div>
              </div>
              <button
                type="button"
                disabled={savingSettings}
                onClick={() => setConfigModalPluginId(null)}
                aria-label="关闭插件配置弹窗"
                className="w-8 h-8 rounded-lg hover:bg-[#E2E8F0]/70 text-[#64748B] hover:text-[#0F172A] inline-flex items-center justify-center transition-colors disabled:opacity-50"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            {/* Modal Body */}
            <div className="flex-1 min-h-0 overflow-y-auto px-6 py-5 bg-[#F8FAFD] space-y-3.5">
              {loadingSettings ? (
                <div className="py-12 text-center space-y-2 text-[#64748B]">
                  <RefreshCw className="w-5 h-5 animate-spin mx-auto text-[#2563EB]" />
                  <div className="text-[12.5px]">正在加载插件配置...</div>
                </div>
              ) : (configModalPlugin.settingsSchema?.length ?? 0) === 0 ? (
                <div className="p-6 rounded-2xl bg-white border border-dashed border-[#CBD5E1] text-center space-y-2.5">
                  <SlidersHorizontal className="w-7 h-7 text-[#94A3B8] mx-auto" />
                  <div className="text-[13.5px] font-semibold text-[#334155]">
                    该插件暂未声明自定义配置项
                  </div>
                  <p className="text-[12px] text-[#64748B] leading-relaxed">
                    在插件的{" "}
                    <code className="px-1.5 py-0.5 rounded bg-[#F1F5F9] border border-[#E2E8F0] font-mono text-[11px]">
                      plugin.json
                    </code>{" "}
                    中添加{" "}
                    <code className="px-1.5 py-0.5 rounded bg-[#F1F5F9] border border-[#E2E8F0] font-mono text-[11px]">
                      settingsSchema
                    </code>{" "}
                    字段后，宿主会自动渲染此配置弹窗并实时同步给插件。
                  </p>
                  <button
                    type="button"
                    onClick={() => {
                      setConfigModalPluginId(null);
                      void handleOpenDocs("dev");
                    }}
                    className="h-8 px-3.5 rounded-lg bg-[#EBF3FF] hover:bg-[#DCEBFF] text-[#1A73F8] text-[12px] font-medium inline-flex items-center gap-1.5"
                  >
                    <BookOpen className="w-3.5 h-3.5" />
                    <span>查看配置项编写规范</span>
                  </button>
                </div>
              ) : (
                (configModalPlugin.settingsSchema ?? []).map((field) => (
                  <div
                    key={field.key}
                    className="p-4 rounded-xl bg-white border border-[#DCE6F5] shadow-[0_1px_4px_rgba(15,23,42,0.025)] space-y-2"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <label className="text-[13px] font-semibold text-[#1E293B]">
                        {field.label}
                      </label>
                      {field.type === "boolean" && renderSettingInput(field)}
                    </div>
                    {field.description && (
                      <p className="text-[11.5px] text-[#64748B] leading-snug">
                        {field.description}
                      </p>
                    )}
                    {field.type !== "boolean" && (
                      <div className="pt-0.5">{renderSettingInput(field)}</div>
                    )}
                    <div className="text-[10.5px] font-mono text-[#94A3B8]">
                      key: {field.key}
                    </div>
                  </div>
                ))
              )}

              {/* Plugin Path & Permissions Metadata */}
              <div className="p-4 rounded-xl bg-white border border-[#E2E8F0] space-y-2 text-[11.5px]">
                <div className="font-semibold text-[#475569]">插件元数据</div>
                {configModalPlugin.pluginDir && (
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className="font-mono text-[#64748B] truncate"
                      title={configModalPlugin.pluginDir}
                    >
                      {configModalPlugin.pluginDir}
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        void handleOpenSinglePluginDir(configModalPlugin)
                      }
                      className="text-[#1A73F8] hover:underline shrink-0 font-medium"
                    >
                      打开目录
                    </button>
                  </div>
                )}
                {configModalPlugin.permissions.length > 0 && (
                  <div className="flex flex-wrap gap-1.5 pt-1">
                    {configModalPlugin.permissions.map((perm) => (
                      <span
                        key={perm}
                        className="px-2 py-0.5 rounded-md bg-[#F8FAFC] border border-[#E2E8F0] text-[10.5px] font-mono text-[#475569]"
                      >
                        {PERMISSION_META[perm]?.label ?? perm} ({perm})
                      </span>
                    ))}
                  </div>
                )}
              </div>
            </div>

            {/* Modal Footer */}
            <div className="px-6 py-3.5 border-t border-[#E5ECF6] bg-white flex items-center justify-between gap-2 shrink-0">
              {(configModalPlugin.settingsSchema?.length ?? 0) > 0 ? (
                <button
                  type="button"
                  disabled={savingSettings}
                  onClick={() => void handleResetSettings()}
                  className="h-8 px-3.5 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#475569] text-[12px] font-medium inline-flex items-center gap-1.5 disabled:opacity-50"
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                  <span>恢复默认</span>
                </button>
              ) : (
                <span />
              )}

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={savingSettings}
                  onClick={() => setConfigModalPluginId(null)}
                  className="h-8 px-4 rounded-lg bg-white hover:bg-[#F1F5F9] border border-[#DCE6F5] text-[#475569] text-[12.5px] font-medium disabled:opacity-50"
                >
                  {(configModalPlugin.settingsSchema?.length ?? 0) > 0
                    ? "取消"
                    : "关闭"}
                </button>
                {(configModalPlugin.settingsSchema?.length ?? 0) > 0 && (
                  <button
                    type="button"
                    disabled={savingSettings}
                    onClick={() => void handleSaveSettings()}
                    className="h-8 px-4 rounded-lg bg-[#2563EB] hover:bg-[#1D4ED8] text-white text-[12.5px] font-semibold inline-flex items-center gap-1.5 shadow-[0_2px_8px_rgba(37,99,235,0.22)] disabled:opacity-50"
                  >
                    <Save className="w-3.5 h-3.5" />
                    <span>{savingSettings ? "保存中..." : "保存配置"}</span>
                  </button>
                )}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Confirm Uninstall Plugin Modal */}
      <ConfirmModal
        open={Boolean(confirmUninstallPlugin)}
        title="确认卸载插件"
        description={`确定要卸载插件「${confirmUninstallPlugin?.name || ""}」吗？卸载后将移除插件文件，且无法恢复。`}
        detail={
          confirmUninstallPlugin
            ? `${confirmUninstallPlugin.id} · v${confirmUninstallPlugin.version}${
                confirmUninstallPlugin.pluginDir
                  ? `\n${confirmUninstallPlugin.pluginDir}`
                  : ""
              }`
            : undefined
        }
        confirmText="确认卸载"
        busy={Boolean(
          confirmUninstallPlugin && busyId === confirmUninstallPlugin.id
        )}
        onCancel={() => setConfirmUninstallPlugin(null)}
        onConfirm={() => {
          if (confirmUninstallPlugin) {
            void handleUninstall(confirmUninstallPlugin);
          }
        }}
      />

      {/* Confirm Delete Market Source Modal */}
      <ConfirmModal
        open={confirmDeleteSourceIdx !== null}
        title="确认删除市场源"
        description={`确定要删除市场源「${
          (confirmDeleteSourceIdx !== null &&
            draftSources[confirmDeleteSourceIdx]?.name) ||
          "未命名市场源"
        }」吗？删除后需点击「保存并刷新市场」才会永久生效。`}
        detail={
          confirmDeleteSourceIdx !== null
            ? draftSources[confirmDeleteSourceIdx]?.url || undefined
            : undefined
        }
        confirmText="确认删除"
        onCancel={() => setConfirmDeleteSourceIdx(null)}
        onConfirm={() => {
          if (confirmDeleteSourceIdx !== null) {
            setDraftSources((prev) =>
              prev.filter((_, i) => i !== confirmDeleteSourceIdx)
            );
          }
          setConfirmDeleteSourceIdx(null);
        }}
      />
    </div>
  );
};
