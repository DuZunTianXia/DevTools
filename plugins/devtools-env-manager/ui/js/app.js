async function loadTab(tab) {
  showBanner("");
  setRefreshLabel(true);
  if (tab === "runtimes") state.scanningRuntimes = true;
  if (tab === "services") state.scanningServices = true;
  render();
  try {
    if (tab === "runtimes") {
      const rt = await callRust("scan_runtimes");
      state.runtimesData = rt;
      if (rt?.os) state.os = rt.os;
      if (rt?.arch) state.arch = rt.arch;
      try {
        void window.DevToolsHost.storage?.set(SCAN_CACHE_KEY, {
          runtimesData: rt,
          savedAtMs: Date.now(),
        });
      } catch (_) {}
      if (state.managingRuntimeId) {
        await loadManagedVersions(state.managingRuntimeId);
      }
    } else if (tab === "services") {
      state.servicesData = await callRust("list_services");
      try {
        void window.DevToolsHost.storage?.set(SERVICES_CACHE_KEY, {
          servicesData: state.servicesData,
          savedAtMs: Date.now(),
        });
      } catch (_) {}
    }
  } catch (e) {
    showBanner("插件后端调用失败: " + (e?.message || e), "err");
  } finally {
    state.scanningRuntimes = false;
    state.scanningServices = false;
    setRefreshLabel(false);
  }
  render();
}

function syncSingleEnvIntoMainCache(envId, detailRes) {
  if (!detailRes || !Array.isArray(detailRes.versions)) return;
  const list = detailRes.versions;
  const primary = list.find((v) => v.active) || list[0] || null;
  const nextVer = primary ? (sanitizeVersion(primary.version) || primary.version) : "";
  const nextCount = list.length;

  if (!state.runtimesData) {
    state.runtimesData = { os: state.os, arch: state.arch, runtimes: [] };
  }
  const runtimes = Array.isArray(state.runtimesData.runtimes) ? [...state.runtimesData.runtimes] : [];
  const idx = runtimes.findIndex((r) => String(r.id || "").toLowerCase() === envId);
  const def = ENV_CATALOG.find((e) => e.id === envId);
  const updatedRec = {
    id: envId,
    name: def?.name || envId,
    category: def?.category || "",
    installed: Boolean(nextVer),
    version: nextVer,
    binPath: primary?.binPath || "",
    versionCount: nextCount,
  };
  if (idx >= 0) runtimes[idx] = { ...runtimes[idx], ...updatedRec };
  else runtimes.push(updatedRec);
  state.runtimesData = { ...state.runtimesData, runtimes };

  state.managedVersionsCache[envId] = {
    ...detailRes,
    cachedAtMs: Date.now(),
  };
  try {
    void window.DevToolsHost.storage?.set(DETAIL_CACHE_KEY, state.managedVersionsCache);
    void window.DevToolsHost.storage?.set(SCAN_CACHE_KEY, {
      runtimesData: state.runtimesData,
      savedAtMs: Date.now(),
    });
  } catch (_) {}
}

async function loadManagedVersions(envId) {
  const fresh = await callRust("list_managed_versions", { envId });
  syncSingleEnvIntoMainCache(envId, fresh);
  if (state.managingRuntimeId === envId) {
    state.managedVersions = fresh;
  }
  return fresh;
}

async function refreshServicesQuietly() {
  try {
    const res = await callRust("list_services");
    state.servicesData = res;
    try {
      void window.DevToolsHost.storage?.set(SERVICES_CACHE_KEY, {
        servicesData: res,
        savedAtMs: Date.now(),
      });
    } catch (_) {}
    render();
  } catch (_) {}
}

async function refreshServiceDetail(serviceId) {
  try {
    const detail = await callRust("get_service_detail", { serviceId });
    state.serviceDetailsCache[serviceId] = detail;
    // Sync running & port into servicesData as well
    if (state.servicesData?.services) {
      state.servicesData = {
        ...state.servicesData,
        services: state.servicesData.services.map((s) =>
          (s.id === "postgresql" ? "pgsql" : s.id) === serviceId
            ? { ...s, running: Boolean(detail.running), port: detail.port || s.port }
            : s
        ),
      };
    }
    if (state.managingRuntimeId === serviceId) {
      render();
    }
    return detail;
  } catch (_) {
    return null;
  }
}

async function handleToggleServiceCard(serviceId, wantStart) {
  const op = wantStart ? "start" : "stop";
  state.togglingServices[serviceId] = wantStart ? "starting" : "stopping";
  render();
  showBanner("");
  try {
    const res = await callRust("control_service", { serviceId, op });
    toast(res?.message || (wantStart ? "服务已启动" : "服务已停止"), "success");
    await Promise.all([
      refreshServicesQuietly(),
      state.serviceDetailsCache[serviceId] ? refreshServiceDetail(serviceId) : Promise.resolve(),
    ]);
  } catch (e) {
    showBanner((wantStart ? "启动" : "停止") + "失败：" + (e?.message || e), "err");
  } finally {
    delete state.togglingServices[serviceId];
    render();
  }
}

async function handleServiceAction(serviceId, op) {
  state.togglingServices[serviceId] = op === "stop" ? "stopping" : "starting";
  state.serviceBusyOp = op;
  render();
  showBanner("");
  try {
    const res = await callRust("control_service", { serviceId, op });
    toast(res?.message || ("已执行 " + op), "success");
    await Promise.all([refreshServiceDetail(serviceId), refreshServicesQuietly()]);
  } catch (e) {
    showBanner("服务控制失败：" + (e?.message || e), "err");
  } finally {
    delete state.togglingServices[serviceId];
    state.serviceBusyOp = "";
    render();
  }
}

async function openManageView(envId) {
  state.managingRuntimeId = envId;
  state.pwdVisible = false;
  if (SERVICE_IDS.has(envId)) {
    state.detailSubTab = "overview";
  } else {
    state.detailSubTab = "versions";
  }
  // 1. Immediately display cached detail versions (0ms, no blank screen)
  const cachedDetail = state.managedVersionsCache[envId] || null;
  state.managedVersions = cachedDetail;
  state.scanningSingleEnv = true;
  render();

  // 2. Background targeted scan ONLY for this single env (+ service detail for service-type envs)
  try {
    const tasks = [loadManagedVersions(envId)];
    if (SERVICE_IDS.has(envId)) {
      tasks.push(refreshServiceDetail(envId));
    }
    const [fresh] = await Promise.all(tasks);
    if (state.managingRuntimeId === envId) {
      state.managedVersions = fresh;
    }
  } catch (_) {
    if (state.managingRuntimeId === envId && !state.managedVersions) {
      state.managedVersions = { envId, versions: [], activeVersion: "" };
    }
  } finally {
    if (state.managingRuntimeId === envId) {
      state.scanningSingleEnv = false;
      render();
      if (state.drawerOpen) {
        const curRt = getMergedEnvs().find((r) => r.id === envId);
        if (curRt) renderDrawerBody(curRt);
      }
    }
  }
}

function selectCategory(cat) {
  state.tab = "runtimes";
  state.selectedCat = cat;
  state.managingRuntimeId = null;
  closeDrawer();
  if (!state.runtimesData) void loadTab("runtimes");
  else render();
}

function selectServices() {
  state.tab = "services";
  state.managingRuntimeId = null;
  closeDrawer();
  if (!state.servicesData) void loadTab("services");
  else render();
}

async function handleActivateVersion(rt, vObj) {
  const key = rt.id + "@" + vObj.rawVersion + "@" + (vObj.binDir || "");
  state.switchingVerKey = key;
  render();
  try {
    const res = await callRust("activate_version", {
      envId: rt.id,
      version: vObj.rawVersion || vObj.version,
      binDir: vObj.binDir || "",
      dir: vObj.dir || "",
    });
    toast(res?.message || ("已切换至 " + rt.name + " " + vObj.version));
    await loadManagedVersions(rt.id);
  } catch (e) {
    showBanner("切换版本失败：" + (e?.message || e), "err");
  } finally {
    state.switchingVerKey = null;
    render();
  }
}

async function handleRemoveVersion(rt, vObj) {
  const confirmed = await openConfirmDialog({
    title: "确认删除版本",
    message: "确定要删除 " + rt.name + " " + vObj.version + " 吗？删除后将移除该版本的本地文件，且无法恢复。",
    detail: vObj.dir || (rt.id + " / " + vObj.version),
    confirmText: "确认删除",
    danger: true,
  });
  if (!confirmed) return;
  try {
    await callRust("remove_version", {
      envId: rt.id,
      version: vObj.version,
      dir: vObj.dir || "",
    });
    toast("已删除 " + rt.name + " " + vObj.version);
    state.scanningSingleEnv = true;
    render();
    await loadManagedVersions(rt.id);
  } catch (e) {
    showBanner("删除版本失败：" + (e?.message || e), "err");
  } finally {
    state.scanningSingleEnv = false;
    render();
  }
}

async function handleOpenVersionDir(envId, version = "", dir = "") {
  try {
    await callRust("open_version_dir", { envId, version, dir });
  } catch (e) {
    showBanner(e?.message || String(e), "err");
  }
}

function syncDownloadDirUi() {
  const cur = state.downloadDir || state.defaultDownloadDir || "默认目录";
  const pathEl = $("drawerPathText");
  if (pathEl) {
    pathEl.textContent = cur;
    pathEl.title = "下载保存路径：" + cur;
  }
}

async function refreshDirSettings() {
  try {
    const res = await callRust("get_scan_dirs");
    state.downloadDir = res?.downloadDir || res?.versionsRoot || "";
    state.defaultDownloadDir = res?.defaultDownloadDir || "";
    syncDownloadDirUi();
    return res;
  } catch (_) {
    return null;
  }
}

async function openScanDirsModal() {
  $("scanDirsModalBackdrop").classList.add("open");
  const res = await refreshDirSettings();
  $("downloadDirInput").value = res?.downloadDir || state.downloadDir || "";
  $("downloadDirInput").placeholder = res?.defaultDownloadDir
    ? ("默认：" + res.defaultDownloadDir)
    : "例如：D:\\DevEnv\\versions（留空则使用默认路径）";
  $("scanDirsTextarea").value = (res?.dirs || []).join("\n");
}

function closeScanDirsModal() {
  $("scanDirsModalBackdrop").classList.remove("open");
}

async function handlePickDownloadDir() {
  const btn = $("pickDownloadDirBtn");
  btn.disabled = true;
  btn.textContent = "选择中...";
  try {
    const initialDir = $("downloadDirInput").value.trim() || state.downloadDir || "";
    const res = await callRust("pick_directory", { initialDir });
    if (res && !res.cancelled && res.path) {
      $("downloadDirInput").value = res.path;
    }
  } catch (e) {
    showBanner("打开文件夹选择器失败：" + (e?.message || e), "err");
  } finally {
    btn.disabled = false;
    btn.textContent = "选择文件夹";
  }
}

function handleResetDownloadDir() {
  $("downloadDirInput").value = state.defaultDownloadDir || "";
  toast("已恢复默认下载路径，点击「保存设置」生效");
}

async function handleOpenDownloadDir() {
  const dir = $("downloadDirInput").value.trim() || state.downloadDir || "";
  await handleOpenVersionDir("", "", dir);
}

async function saveScanDirs() {
  const downloadDir = $("downloadDirInput").value.trim();
  const dirsText = $("scanDirsTextarea").value || "";
  try {
    const res = await callRust("save_scan_dirs", { downloadDir, dirsText });
    state.downloadDir = res?.downloadDir || downloadDir || state.defaultDownloadDir;
    syncDownloadDirUi();
    closeScanDirsModal();
    toast("目录设置已保存，正在刷新本地版本...");
    if (state.tab === "runtimes" && state.managingRuntimeId) {
      await openManageView(state.managingRuntimeId);
    } else {
      await loadTab(state.tab);
    }
  } catch (e) {
    showBanner("保存目录设置失败：" + (e?.message || e), "err");
  }
}

async function controlService(serviceId, op) {
  showBanner("");
  try {
    const res = await callRust("control_service", { serviceId, op });
    toast(res?.message || ("已发送 " + op + " 指令"));
    await loadTab("services");
  } catch (e) {
    showBanner(e?.message || String(e), "err");
  }
}

$("servicesNavBtn").onclick = () => selectServices();
$("searchInput").oninput = (e) => { state.query = e.target.value; render(); };
$("refreshBtn").onclick = () => {
  if (state.tab === "runtimes" && state.managingRuntimeId) {
    void openManageView(state.managingRuntimeId);
  } else {
    void loadTab(state.tab);
  }
};
$("drawerCloseBtn").onclick = closeDrawer;
$("drawerBackdrop").onclick = (e) => { if (e.target === $("drawerBackdrop")) closeDrawer(); };
$("drawerReloadBtn").onclick = () => {
  const rt = getMergedEnvs().find((r) => r.id === state.managingRuntimeId);
  if (rt) void loadDrawerVersions(rt, true);
};
$("sideSourceSelect").onchange = (e) => void switchActiveSource(e.target.value);
$("drawerSourceSelect").onchange = (e) => void switchActiveSource(e.target.value);
$("sideManageSourceBtn").onclick = openSourceModal;
$("drawerManageSourceBtn").onclick = openSourceModal;
$("sourceModalCloseBtn").onclick = closeSourceModal;
$("sourceModalDoneBtn").onclick = closeSourceModal;
$("sourceModalBackdrop").onclick = (e) => { if (e.target === $("sourceModalBackdrop")) closeSourceModal(); };
$("srcSaveBtn").onclick = () => void handleSaveSourceForm();
$("srcCancelEditBtn").onclick = resetSourceForm;
$("srcResetBtn").onclick = () => void handleResetDefaultSources();
$("scanDirsBtn").onclick = () => void openScanDirsModal();
$("drawerChangePathBtn").onclick = () => void openScanDirsModal();
$("pickDownloadDirBtn").onclick = () => void handlePickDownloadDir();
$("openDownloadDirBtn").onclick = () => void handleOpenDownloadDir();
$("resetDownloadDirBtn").onclick = handleResetDownloadDir;
$("scanDirsCloseBtn").onclick = closeScanDirsModal;
$("scanDirsCancelBtn").onclick = closeScanDirsModal;
$("scanDirsModalBackdrop").onclick = (e) => { if (e.target === $("scanDirsModalBackdrop")) closeScanDirsModal(); };
$("scanDirsSaveBtn").onclick = () => void saveScanDirs();

setRefreshLabel(false);
// 0ms immediate first paint: render full sidebar + all 19 environment cards right away
render();

(async function boot() {
  let hasCachedRuntimes = false;
  try {
    const [settings, savedSources, scanSnap, svcSnap, detailCache] = await Promise.all([
      window.DevToolsHost.settings.getAll().catch(() => ({})),
      window.DevToolsHost.storage?.get("env_download_sources_v1").catch(() => null),
      window.DevToolsHost.storage?.get(SCAN_CACHE_KEY).catch(() => null),
      window.DevToolsHost.storage?.get(SERVICES_CACHE_KEY).catch(() => null),
      window.DevToolsHost.storage?.get(DETAIL_CACHE_KEY).catch(() => null),
      loadPersistentCache(),
    ]);
    if (detailCache && typeof detailCache === "object" && !Array.isArray(detailCache)) {
      state.managedVersionsCache = detailCache;
    }
    if (svcSnap?.servicesData && Array.isArray(svcSnap.servicesData.services)) {
      state.servicesData = svcSnap.servicesData;
    }
    if (settings?.defaultTab === "services") state.tab = "services";
    if (savedSources && Array.isArray(savedSources.sources) && savedSources.sources.length > 0) {
      const hasOfficial = savedSources.sources.some((s) => s.id === "official");
      state.sources = hasOfficial
        ? savedSources.sources
        : [DEFAULT_DOWNLOAD_SOURCES[0], ...savedSources.sources];
      if (savedSources.activeSourceId && state.sources.some((s) => s.id === savedSources.activeSourceId)) {
        state.activeSourceId = savedSources.activeSourceId;
      }
    }
    // Use persisted local scan snapshot directly without re-scanning on every visit
    if (scanSnap?.runtimesData && Array.isArray(scanSnap.runtimesData.runtimes)) {
      state.runtimesData = scanSnap.runtimesData;
      if (scanSnap.runtimesData.os) state.os = scanSnap.runtimesData.os;
      if (scanSnap.runtimesData.arch) state.arch = scanSnap.runtimesData.arch;
      hasCachedRuntimes = true;
    }
    if (window.DevToolsHost.onEvent) {
      window.DevToolsHost.onEvent((eventName, payload) => {
        if (eventName === "settings_changed" && payload) {
          if (payload.defaultTab === "services") selectServices();
          else if (payload.defaultTab === "runtimes") selectCategory("全部");
        } else if (eventName === "theme_changed" && payload) {
          const root = document.documentElement;
          for (const [k, v] of Object.entries(payload)) root.style.setProperty("--dt-" + k, v);
        }
      });
    }
  } catch (_) {}
  syncSourceSelectors();
  void refreshDirSettings();
  if (state.tab === "runtimes" && hasCachedRuntimes) {
    render();
    void refreshServicesQuietly();
  } else {
    await loadTab(state.tab);
    if (state.tab === "runtimes") void refreshServicesQuietly();
  }
})();
