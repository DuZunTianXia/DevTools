async function loadDrawerVersions(rt, forceRefresh = false) {
  const src = getActiveSource();
  const cacheKey = rt.id + "::" + src.id + "::" + src.url + "::" + src.kind;
  state.drawerError = "";
  $("drawerSourceNote").textContent = "来源：" + src.name;
  $("drawerReloadBtn").innerHTML = SVG_UI.refresh + "<span>刷新</span>";

  const cached = remoteCache.get(cacheKey);
  const isFresh =
    cached &&
    Array.isArray(cached.items) &&
    cached.items.length > 0 &&
    cached.cachedAtMs &&
    Date.now() - cached.cachedAtMs < CACHE_TTL_MS;

  if (!forceRefresh && isFresh) {
    state.drawerLoading = false;
    state.drawerVersions = cached.items;
    state.drawerSourceProvider = (cached.provider || src.name) + " · " + formatCacheAge(cached.cachedAtMs);
    renderDrawerBody(rt);
    return;
  }

  // Stale-while-revalidate: show stale local cache immediately while updating in background
  if (!forceRefresh && cached && Array.isArray(cached.items) && cached.items.length > 0) {
    state.drawerLoading = false;
    state.drawerVersions = cached.items;
    state.drawerSourceProvider = (cached.provider || src.name) + " · 正在更新缓存...";
    renderDrawerBody(rt);
  } else {
    state.drawerLoading = true;
    state.drawerVersions = [];
    renderDrawerBody(rt);
  }

  try {
    const res = await fetchLiveVersions(rt.id, src);
    const entry = {
      items: res.items || [],
      provider: res.provider || src.name,
      cachedAtMs: Date.now(),
    };
    if (entry.items.length > 0) {
      remoteCache.set(cacheKey, entry);
      void savePersistentCache();
    }
    if (state.drawerOpen && state.managingRuntimeId === rt.id && getActiveSource().id === src.id) {
      state.drawerVersions = entry.items;
      state.drawerSourceProvider = entry.provider + " · 刚刚更新";
      $("drawerSourceNote").textContent = "来源：" + state.drawerSourceProvider;
      state.drawerLoading = false;
      renderDrawerBody(rt);
    }
  } catch (e) {
    if (state.drawerOpen && state.managingRuntimeId === rt.id && getActiveSource().id === src.id) {
      if (!forceRefresh && cached && cached.items?.length) {
        state.drawerSourceProvider = (cached.provider || src.name) + " · 离线缓存 (" + formatCacheAge(cached.cachedAtMs) + ")";
        toast("在线刷新失败，已展示本地缓存列表");
      } else {
        state.drawerError = e?.message || String(e);
      }
      state.drawerLoading = false;
      renderDrawerBody(rt);
    }
  }
}

function normalizeVerForMatch(raw) {
  const s = String(raw || "").trim();
  if (!s) return "";
  if (s.startsWith("RELEASE.")) return s.split(/\s+/)[0].toLowerCase();
  return s
    .replace(/^(?:jdk-?|go|v)/i, "")
    .replace(/-LTS$/i, "")
    .replace(/\+.*$/, "")
    .replace(/\.windows\.\d+$/i, "")
    .trim()
    .toLowerCase();
}

function buildInstalledVerSet(rt) {
  const set = new Set();
  const add = (v) => {
    if (!v) return;
    const raw = String(v).trim().toLowerCase();
    const norm = normalizeVerForMatch(v);
    if (raw) set.add(raw);
    if (norm) set.add(norm);
  };
  if (rt?.version) add(rt.version);
  for (const v of (state.managedVersions?.versions || [])) {
    add(v.version);
    add(v.metaVersion);
    // Also extract folder name if dir ends with version folder
    if (v.dir) {
      const leaf = String(v.dir).split(/[\\/]/).filter(Boolean).pop();
      if (leaf && /^\d|^v\d|^RELEASE\./i.test(leaf)) add(leaf);
    }
  }
  return set;
}

function isVersionAlreadyLocal(installedSet, ver) {
  if (!ver) return false;
  const raw = String(ver).trim().toLowerCase();
  const norm = normalizeVerForMatch(ver);
  return installedSet.has(raw) || (norm && installedSet.has(norm));
}
function formatSpeed(bps) {
  const n = Number(bps);
  if (!n || n <= 0) return "";
  if (n >= 1024 * 1024) return (n / (1024 * 1024)).toFixed(2) + " MB/s";
  if (n >= 1024) return (n / 1024).toFixed(0) + " KB/s";
  return n + " B/s";
}

function renderDownloadProgressBlock(job) {
  if (!job) return "";
  const isConnecting = job.phase === "connecting";
  const isExtracting = job.phase === "extracting";
  const hasPct = typeof job.percent === "number" && job.percent >= 0;
  const pctNum = isExtracting ? 100 : (hasPct ? Math.min(100, Math.max(0, job.percent)) : 0);
  const fillCls = isExtracting
    ? "dl-progress-fill extracting"
    : (isConnecting || !hasPct ? "dl-progress-fill indeterminate" : "dl-progress-fill");
  const widthStyle = isExtracting ? "100%" : (hasPct ? pctNum + "%" : "38%");

  let leftText = "正在连接下载源...";
  if (isExtracting) {
    leftText = "下载完成 (" + (fmtSize(job.downloadedBytes) || "-") + ")，正在自动解压安装...";
  } else if (job.phase === "downloading") {
    const dl = fmtSize(job.downloadedBytes) || "0 KB";
    const tot = job.totalBytes > 0 ? (" / " + fmtSize(job.totalBytes)) : "";
    const spd = formatSpeed(job.speedBps);
    leftText = dl + tot + (spd ? " · " + spd : "");
  }

  const rightText = isExtracting
    ? "解压中..."
    : isConnecting
    ? "连接中"
    : hasPct
    ? pctNum + "%"
    : "下载中";

  return (
    '<div class="dl-progress-wrap">' +
      '<div class="dl-progress-track">' +
        '<div class="' + fillCls + '" style="width:' + widthStyle + ';"></div>' +
      '</div>' +
      '<div class="dl-progress-meta">' +
        '<span>' + esc(leftText) + '</span>' +
        '<span class="dl-progress-pct">' + esc(rightText) + '</span>' +
      '</div>' +
    '</div>'
  );
}

function renderDrawerBody(rt) {
  const body = $("drawerBody");
  const src = getActiveSource();
  if (state.drawerSourceProvider) {
    $("drawerSourceNote").textContent = "来源：" + state.drawerSourceProvider;
  }
  if (state.drawerLoading) {
    body.innerHTML =
      '<div class="empty">' +
        '<span class="spin" style="display:inline-flex;color:var(--dt-primary);">' + SVG_UI.refresh + '</span>' +
        '<div>正在从「' + esc(src.name) + '」动态获取 ' + esc(rt.name) + ' 最新版本列表...</div>' +
      '</div>';
    return;
  }
  if (state.drawerError) {
    const fallbackId = src.kind === "official" ? (state.sources.find((s) => s.kind !== "official")?.id || "official") : "official";
    const fallbackName = state.sources.find((s) => s.id === fallbackId)?.name || "官方源";
    body.innerHTML =
      '<div class="empty">' +
        '<div style="color:#DC2626;font-weight:600;">从「' + esc(src.name) + '」获取列表失败</div>' +
        '<div style="font-size:11.5px;max-width:340px;word-break:break-all;">' + esc(state.drawerError) + '</div>' +
        '<div style="display:flex;gap:8px;margin-top:4px;">' +
          '<button id="drawerRetryBtn" class="btn btn-sm btn-primary" type="button">重试</button>' +
          '<button id="drawerSwitchSrcBtn" class="btn btn-sm" type="button">切换到' + esc(fallbackName) + '</button>' +
        '</div>' +
      '</div>';
    $("drawerRetryBtn").onclick = () => void loadDrawerVersions(rt, true);
    $("drawerSwitchSrcBtn").onclick = () => void switchActiveSource(fallbackId);
    return;
  }
  if (!state.drawerVersions.length) {
    body.innerHTML = '<div class="empty">当前源「' + esc(src.name) + '」暂未返回适配 ' + esc(state.os + "/" + state.arch) + ' 的版本，可切换其他源重试</div>';
    return;
  }

  const installedSet = buildInstalledVerSet(rt);
  body.innerHTML = state.drawerVersions
    .map((item, idx) => {
      const dlKey = rt.id + "@" + item.version;
      const isBusy = state.downloadingKey === dlKey;
      const activeJob = isBusy ? state.activeDownload : null;
      const alreadyLocal = isVersionAlreadyLocal(installedSet, item.version);
      return (
        '<div class="dl-item ' + (isBusy ? "downloading" : "") + '">' +
          '<div class="dl-item-top">' +
            '<div class="dl-info">' +
              '<div class="dl-ver">' +
                '<span>' + esc(item.version) + '</span>' +
                (item.tag ? '<span class="badge ' + (/LTS|推荐|Stable|Latest/i.test(item.tag) ? "ok" : "run") + '">' + esc(item.tag) + '</span>' : '') +
              '</div>' +
              '<div class="dl-meta" title="' + esc(item.url) + '">' + esc(item.note || item.fileName) + '</div>' +
            '</div>' +
            '<div class="dl-actions">' +
              '<button class="btn btn-sm btn-icon" data-ext-idx="' + idx + '" title="在浏览器中打开下载地址" type="button">' + SVG_UI.external + '</button>' +
              (isBusy
                ? '<button class="btn btn-sm btn-danger" data-cancel-dl="1" type="button">取消</button>'
                : alreadyLocal
                ? '<button class="btn btn-sm btn-ok" disabled style="opacity:0.85;cursor:default;" type="button">' + SVG_UI.check + '<span>已安装</span></button>'
                : '<button class="btn btn-sm btn-primary" data-dl-idx="' + idx + '" ' + (state.downloadingKey ? "disabled" : "") + ' type="button">下载</button>') +
            '</div>' +
          '</div>' +
          (isBusy && activeJob ? renderDownloadProgressBlock(activeJob) : '') +
        '</div>'
      );
    })
    .join("");

  body.querySelectorAll("[data-ext-idx]").forEach((btn) => {
    btn.onclick = () => {
      const item = state.drawerVersions[Number(btn.dataset.extIdx)];
      if (item?.url) window.open(item.url, "_blank", "noopener,noreferrer");
    };
  });
  body.querySelectorAll("[data-dl-idx]").forEach((btn) => {
    btn.onclick = () => {
      const item = state.drawerVersions[Number(btn.dataset.dlIdx)];
      if (item) void handleDownloadVersion(rt, item);
    };
  });
  body.querySelectorAll("[data-cancel-dl]").forEach((btn) => {
    btn.onclick = () => void handleCancelDownload();
  });
}

let downloadPollTimer = null;
function stopDownloadPoll() {
  if (downloadPollTimer) {
    clearInterval(downloadPollTimer);
    downloadPollTimer = null;
  }
}

async function handleCancelDownload() {
  const job = state.activeDownload;
  if (!job?.jobId) return;
  stopDownloadPoll();
  try {
    await callRust("cancel_download", { jobId: job.jobId });
  } catch (_) {}
  state.downloadingKey = null;
  state.activeDownload = null;
  toast("已取消下载任务");
  const rt = getMergedEnvs().find((r) => r.id === state.managingRuntimeId);
  if (state.drawerOpen && rt) renderDrawerBody(rt);
  render();
}

async function handleDownloadVersion(rt, item) {
  const src = getActiveSource();
  const dlKey = rt.id + "@" + item.version;
  state.downloadingKey = dlKey;
  state.activeDownload = {
    jobId: "",
    envId: rt.id,
    envName: rt.name,
    version: item.version,
    fileName: item.fileName || "",
    phase: "connecting",
    percent: item.sizeBytes > 0 ? 0 : -1,
    downloadedBytes: 0,
    totalBytes: item.sizeBytes || 0,
    speedBps: 0,
  };
  renderDrawerBody(rt);
  render();
  toast("开始从「" + src.name + "」下载 " + rt.name + " " + item.version);

  try {
    const started = await callRust("start_download", {
      envId: rt.id,
      version: item.version,
      url: item.url,
      fileName: item.fileName || "",
      source: src.name,
      expectedSize: String(item.sizeBytes || 0),
    });
    const jobId = started?.jobId;
    if (!jobId) throw new Error("后端未返回下载任务 ID");
    state.activeDownload = { ...state.activeDownload, ...started, envName: rt.name };
    renderDrawerBody(rt);
    render();

    stopDownloadPoll();
    let polling = false;
    downloadPollTimer = setInterval(async () => {
      if (polling) return;
      polling = true;
      try {
        const prog = await callRust("get_download_progress", { jobId });
        if (!state.activeDownload || state.activeDownload.jobId !== jobId) {
          stopDownloadPoll();
          return;
        }
        state.activeDownload = { ...state.activeDownload, ...prog, envName: rt.name };

        if (prog.phase === "done") {
          stopDownloadPoll();
          state.downloadingKey = null;
          state.activeDownload = null;
          await loadManagedVersions(rt.id);
          toast(rt.name + " " + item.version + (prog.extracted ? " 已下载并自动解压完成！" : " 已下载到本地目录！"));
          if (state.drawerOpen && state.managingRuntimeId === rt.id) {
            const freshRt = getMergedEnvs().find((r) => r.id === rt.id) || rt;
            renderDrawerBody(freshRt);
          }
          render();
          return;
        }

        if (prog.phase === "error") {
          stopDownloadPoll();
          state.downloadingKey = null;
          state.activeDownload = null;
          showBanner("下载失败：" + (prog.error || "未知错误"), "err");
          toast("下载失败，可在右上角切换其他下载源重试");
          if (state.drawerOpen && state.managingRuntimeId === rt.id) {
            renderDrawerBody(rt);
          }
          render();
          return;
        }

        if (prog.phase === "cancelled") {
          stopDownloadPoll();
          state.downloadingKey = null;
          state.activeDownload = null;
          if (state.drawerOpen && state.managingRuntimeId === rt.id) {
            renderDrawerBody(rt);
          }
          render();
          return;
        }

        // Live progress repaint
        if (state.drawerOpen && state.managingRuntimeId === rt.id) {
          renderDrawerBody(rt);
        }
        if (state.managingRuntimeId === rt.id) {
          const liveSlot = document.getElementById("detailActiveDownloadSlot");
          if (liveSlot) {
            liveSlot.innerHTML = renderActiveDownloadCard(state.activeDownload);
            const cBtn = liveSlot.querySelector("[data-cancel-dl]");
            if (cBtn) cBtn.onclick = () => void handleCancelDownload();
          }
        }
      } catch (_) {
        // Transient poll error; keep polling
      } finally {
        polling = false;
      }
    }, 300);
  } catch (e) {
    stopDownloadPoll();
    state.downloadingKey = null;
    state.activeDownload = null;
    showBanner("启动下载失败：" + (e?.message || e), "err");
    toast("启动下载失败，请先热重载插件以启用最新后端");
    if (state.drawerOpen) renderDrawerBody(rt);
    render();
  }
}

function renderActiveDownloadCard(job) {
  if (!job) return "";
  return (
    '<div class="active-dl-card">' +
      '<div class="active-dl-top">' +
        '<span class="active-dl-title">' + SVG_UI.download + '<span>正在下载 ' + esc(job.envName || job.envId) + ' ' + esc(job.version) + '</span></span>' +
        '<button class="btn btn-sm btn-danger" data-cancel-dl="1" type="button">取消下载</button>' +
      '</div>' +
      renderDownloadProgressBlock(job) +
    '</div>'
  );
}

function openDownloadDrawer(rt) {
  state.drawerOpen = true;
  $("drawerLogo").innerHTML = logoImg(rt.id, rt.name);
  $("drawerTitle").textContent = "下载 " + rt.name + " 新版本";
  $("drawerSub").textContent = "当前版本：" + (rt.version || "暂无");
  syncSourceSelectors();
  if (typeof syncDownloadDirUi === "function") syncDownloadDirUi();
  $("drawerBackdrop").classList.add("open");
  void loadDrawerVersions(rt, false);
}

function closeDrawer() {
  state.drawerOpen = false;
  $("drawerBackdrop").classList.remove("open");
}
