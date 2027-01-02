const state = {
  tab: "runtimes",
  selectedCat: "全部",
  query: "",
  sources: DEFAULT_DOWNLOAD_SOURCES.map((s) => ({ ...s })),
  activeSourceId: "huaweicloud",
  editingSourceId: null,
  os: "windows",
  arch: "x86_64",
  managingRuntimeId: null,
  managedVersions: null,
  managedVersionsCache: {},
  scanningSingleEnv: false,
  switchingVerKey: null,
  drawerOpen: false,
  drawerLoading: false,
  drawerError: "",
  drawerVersions: [],
  drawerSourceProvider: "",
  downloadingKey: null,
  activeDownload: null, // { jobId, envId, envName, version, phase, percent, downloadedBytes, totalBytes, speedBps, fileName }
  runtimesData: null,
  servicesData: null,
  scanningRuntimes: false,
  scanningServices: false,
  downloadDir: "",
  defaultDownloadDir: "",
  // Service dedicated management state
  detailSubTab: "overview", // "overview" | "versions" | "config" | "logs"
  serviceDetailsCache: {},
  togglingServices: {},
  serviceBusyOp: "",
  pwdVisible: false,
};

const SCAN_CACHE_KEY = "env_local_scan_snapshot_v1";
const SERVICES_CACHE_KEY = "env_services_snapshot_v1";
const DETAIL_CACHE_KEY = "env_detail_versions_cache_v1";
const CACHE_STORAGE_KEY = "env_remote_versions_cache_v1";
const CACHE_TTL_MS = 6 * 60 * 60 * 1000; // 6 hours persistent disk cache
const MAX_CACHE_ENTRIES = 80;
const remoteCache = new Map();
const $ = (id) => document.getElementById(id);

function formatCacheAge(tsMs) {
  if (!tsMs) return "";
  const diffSec = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
  if (diffSec < 60) return "刚刚缓存";
  if (diffSec < 3600) return Math.floor(diffSec / 60) + " 分钟前缓存";
  return Math.floor(diffSec / 3600) + " 小时前缓存";
}

async function loadPersistentCache() {
  try {
    const saved = await window.DevToolsHost.storage?.get(CACHE_STORAGE_KEY);
    if (saved && typeof saved === "object" && !Array.isArray(saved)) {
      const now = Date.now();
      for (const [k, v] of Object.entries(saved)) {
        if (v && Array.isArray(v.items) && v.items.length > 0 && v.cachedAtMs && now - v.cachedAtMs < CACHE_TTL_MS * 4) {
          remoteCache.set(k, v);
        }
      }
    }
  } catch (_) {}
}

async function savePersistentCache() {
  try {
    if (remoteCache.size > MAX_CACHE_ENTRIES) {
      const sorted = Array.from(remoteCache.entries()).sort(
        (a, b) => (a[1]?.cachedAtMs || 0) - (b[1]?.cachedAtMs || 0)
      );
      const toDrop = sorted.length - MAX_CACHE_ENTRIES;
      for (let i = 0; i < toDrop; i++) {
        remoteCache.delete(sorted[i][0]);
      }
    }
    const obj = {};
    for (const [k, v] of remoteCache.entries()) {
      obj[k] = v;
    }
    await window.DevToolsHost.storage?.set(CACHE_STORAGE_KEY, obj);
  } catch (_) {}
}

async function invalidateSourceCache(sourceId) {
  let changed = false;
  for (const key of Array.from(remoteCache.keys())) {
    if (!sourceId || key.includes("::" + sourceId + "::")) {
      remoteCache.delete(key);
      changed = true;
    }
  }
  if (changed) await savePersistentCache();
}

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function getActiveSource() {
  return (
    state.sources.find((s) => s.id === state.activeSourceId) ||
    state.sources[0] ||
    DEFAULT_DOWNLOAD_SOURCES[0]
  );
}

function trimSlash(u) {
  return String(u || "").trim().replace(/\/+$/, "");
}

function withSlash(u) {
  const s = String(u || "").trim();
  return s.endsWith("/") ? s : s + "/";
}

function fmtSize(bytes) {
  const n = Number(bytes);
  if (!n || n <= 0) return "";
  if (n >= 1024 * 1024 * 1024) return (n / (1024 * 1024 * 1024)).toFixed(2) + " GB";
  if (n >= 1024 * 1024) return (n / (1024 * 1024)).toFixed(1) + " MB";
  if (n >= 1024) return (n / 1024).toFixed(0) + " KB";
  return n + " B";
}

function sanitizeVersion(raw) {
  const s = String(raw || "").trim();
  if (!s) return "";
  const lower = s.toLowerCase();
  if (
    lower.includes("was not found") ||
    lower.includes("microsoft store") ||
    lower.includes("is not recognized") ||
    lower.includes("no such file") ||
    lower.includes("cannot find")
  ) {
    return "";
  }
  if (s.startsWith("RELEASE.")) return s.split(/\s+/)[0];
  const match = s.match(/(?:v|V|go)?(\d+\.\d+(?:\.\d+)?)/);
  if (match) return match[1];
  return s.length > 28 ? "" : s;
}

function compareSemverDesc(a, b) {
  const pa = String(a).replace(/^v/i, "").split(/[^0-9]+/).filter(Boolean).map(Number);
  const pb = String(b).replace(/^v/i, "").split(/[^0-9]+/).filter(Boolean).map(Number);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i++) {
    const diff = (pb[i] || 0) - (pa[i] || 0);
    if (diff !== 0) return diff;
  }
  return String(b).localeCompare(String(a));
}

function logoImg(id, alt) {
  const src = BRAND_LOGOS[id] || BRAND_LOGOS.java;
  return '<img src="' + src + '" alt="' + esc(alt) + '" />';
}

function setRefreshLabel(busy) {
  $("refreshBtn").innerHTML = busy ? "刷新中..." : SVG_UI.refresh + "<span>刷新</span>";
  $("refreshBtn").disabled = Boolean(busy);
}

let toastTimer = null;
function toast(msg, tone = "success", title) {
  if (!msg) return;
  if (window.DevToolsHost?.ui?.toast) {
    void window.DevToolsHost.ui.toast(msg, tone, title ? { title } : undefined);
    return;
  }
  const el = $("toast");
  if (!el) return;
  el.textContent = msg;
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 2500);
}

function showBanner(msg, type = "ok") {
  const el = $("banner");
  if (!msg) {
    if (el) { el.className = "banner"; el.textContent = ""; }
    return;
  }
  if (window.DevToolsHost?.ui?.toast) {
    const tone = type === "err" ? "error" : type === "warn" ? "warning" : "success";
    void window.DevToolsHost.ui.toast(msg, tone);
    if (el) { el.className = "banner"; el.textContent = ""; }
    return;
  }
  if (el) {
    el.className = "banner " + type;
    el.textContent = msg;
  }
}

let confirmModalResolver = null;
function closeConfirmDialog(accepted) {
  const backdrop = $("confirmModalBackdrop");
  if (backdrop) backdrop.classList.remove("open");
  if (confirmModalResolver) {
    const resolve = confirmModalResolver;
    confirmModalResolver = null;
    resolve(Boolean(accepted));
  }
}

function openConfirmDialog(opts = {}) {
  const backdrop = $("confirmModalBackdrop");
  if (!backdrop) return Promise.resolve(true);
  const titleEl = $("confirmModalTitle");
  const msgEl = $("confirmModalMsg");
  const detailEl = $("confirmModalDetail");
  const okBtn = $("confirmModalOkBtn");
  const cancelBtn = $("confirmModalCancelBtn");
  const closeBtn = $("confirmModalCloseBtn");
  const headEl = backdrop.querySelector(".confirm-head");

  const isDanger = opts.danger !== false;
  if (titleEl) titleEl.textContent = opts.title || "确认删除";
  if (msgEl) msgEl.textContent = opts.message || "确定要继续执行此操作吗？";
  if (detailEl) {
    if (opts.detail) {
      detailEl.textContent = opts.detail;
      detailEl.style.display = "block";
    } else {
      detailEl.textContent = "";
      detailEl.style.display = "none";
    }
  }
  if (okBtn) {
    okBtn.textContent = opts.confirmText || (isDanger ? "确认删除" : "确认");
    okBtn.className = isDanger ? "btn btn-sm btn-solid-danger" : "btn btn-sm btn-primary";
    okBtn.onclick = () => closeConfirmDialog(true);
  }
  if (headEl) headEl.classList.toggle("is-warn", !isDanger);
  if (cancelBtn) {
    cancelBtn.textContent = opts.cancelText || "取消";
    cancelBtn.onclick = () => closeConfirmDialog(false);
  }
  if (closeBtn) closeBtn.onclick = () => closeConfirmDialog(false);
  backdrop.onclick = (e) => {
    if (e.target === backdrop) closeConfirmDialog(false);
  };

  if (confirmModalResolver) {
    confirmModalResolver(false);
    confirmModalResolver = null;
  }
  backdrop.classList.add("open");
  return new Promise((resolve) => {
    confirmModalResolver = resolve;
  });
}

async function callRust(action, payload = {}) {
  const rpc = await window.DevToolsHost.invokeBackend(action, JSON.stringify(payload));
  if (!rpc || !rpc.ok) throw new Error(rpc?.stderr || rpc?.output || "Rust 插件后端返回失败");
  const rawText = typeof rpc.output === "string" ? rpc.output.trim() : "";
  if (!rawText) return {};
  const parsed = JSON.parse(rawText);
  if (parsed?.error) throw new Error(parsed.error.message || JSON.stringify(parsed.error));
  return parsed?.result ?? parsed;
}

async function fetchRemoteText(url) {
  const res = await callRust("fetch_url", { url });
  if (!res || typeof res.body !== "string") throw new Error("远程响应为空");
  return res.body;
}

async function fetchRemoteJson(url) {
  const text = await fetchRemoteText(url);
  return JSON.parse(text);
}

function applySourceProxy(url, src) {
  if (!src || src.kind === "official") return url;
  if (src.kind === "proxy" && src.url) {
    return withSlash(src.url) + url;
  }
  // For third-party mirrors, accelerate GitHub Release links via configured proxy source if available
  if (url.startsWith("https://github.com/")) {
    const proxySrc = state.sources.find((s) => s.kind === "proxy" && s.url);
    if (proxySrc) return withSlash(proxySrc.url) + url;
  }
  return url;
}

function parseHtmlDirLinks(html, regex) {
  const set = new Set();
  let m;
  const re = new RegExp(regex.source, "gi");
  while ((m = re.exec(html)) !== null) {
    if (m[1]) set.add(m[1]);
  }
  return Array.from(set);
}

// =========================================================================
// Dynamic Live Release Fetchers Supporting Official + Multiple Named 3rd-Party Sources

function getMergedEnvs() {
  const detectedMap = new Map();
  const countMap = new Map();
  const rawRuntimes = state.runtimesData?.runtimes || [];
  const rawServices = state.servicesData?.services || [];
  for (const item of [...rawRuntimes, ...rawServices]) {
    const key = String(item.id || "").toLowerCase();
    const ver = sanitizeVersion(item.version);
    if (ver && !detectedMap.has(key)) {
      detectedMap.set(key, ver);
    }
    if (typeof item.versionCount === "number" && item.versionCount > (countMap.get(key) || 0)) {
      countMap.set(key, item.versionCount);
    }
  }
  return ENV_CATALOG.map((def) => {
    let version = "";
    let versionCount = 0;
    for (const alias of def.aliases) {
      if (detectedMap.has(alias)) {
        version = detectedMap.get(alias);
        versionCount = countMap.get(alias) || 1;
        break;
      }
    }
    return { id: def.id, name: def.name, category: def.category, version, versionCount };
  });
}
