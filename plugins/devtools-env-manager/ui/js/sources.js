async function persistSources() {
  try {
    await window.DevToolsHost.storage.set("env_download_sources_v1", {
      activeSourceId: state.activeSourceId,
      sources: state.sources,
    });
  } catch (_) {}
}

function syncSourceSelectors() {
  const officialList = state.sources.filter((s) => s.kind === "official");
  const thirdPartyList = state.sources.filter((s) => s.kind !== "official");
  const buildOptions = () => {
    let html = "";
    if (officialList.length) {
      html += '<optgroup label="官方源">' +
        officialList.map((s) => '<option value="' + esc(s.id) + '">' + esc(s.name) + '</option>').join("") +
      '</optgroup>';
    }
    if (thirdPartyList.length) {
      html += '<optgroup label="第三方源 (' + thirdPartyList.length + ')">' +
        thirdPartyList.map((s) => '<option value="' + esc(s.id) + '">' + esc(s.name) + '</option>').join("") +
      '</optgroup>';
    }
    return html;
  };
  const optHtml = buildOptions();
  $("sideSourceSelect").innerHTML = optHtml;
  $("sideSourceSelect").value = state.activeSourceId;
  $("drawerSourceSelect").innerHTML = optHtml;
  $("drawerSourceSelect").value = state.activeSourceId;

  const active = getActiveSource();
  $("sideSourceMeta").textContent = active.url || "";
  $("sideSourceMeta").title = active.name + " · " + (active.url || "");
  $("drawerOsNote").textContent = state.os + "/" + state.arch;
}

async function switchActiveSource(sourceId) {
  if (!state.sources.some((s) => s.id === sourceId)) return;
  state.activeSourceId = sourceId;
  syncSourceSelectors();
  await persistSources();
  const active = getActiveSource();
  toast("已切换下载源：" + active.name);
  if (state.drawerOpen && state.managingRuntimeId) {
    const rt = getMergedEnvs().find((r) => r.id === state.managingRuntimeId);
    if (rt) void loadDrawerVersions(rt, false);
  }
  renderSourceModalList();
}

function openSourceModal() {
  resetSourceForm();
  renderSourceModalList();
  $("sourceModalBackdrop").classList.add("open");
}

function closeSourceModal() {
  $("sourceModalBackdrop").classList.remove("open");
  resetSourceForm();
}

function resetSourceForm() {
  state.editingSourceId = null;
  $("srcFormTitle").textContent = "新增第三方源";
  $("srcNameInput").value = "";
  $("srcUrlInput").value = "";
  $("srcKindSelect").value = "mirror";
  $("srcSaveBtn").textContent = "添加并启用";
  $("srcCancelEditBtn").style.display = "none";
}

function renderSourceModalList() {
  const listEl = $("sourceListEl");
  listEl.innerHTML = state.sources
    .map((src) => {
      const isActive = src.id === state.activeSourceId;
      const kindBadge =
        src.kind === "official"
          ? '<span class="badge ok">官方</span>'
          : src.kind === "proxy"
          ? '<span class="badge purple">代理加速</span>'
          : '<span class="badge run">第三方镜像</span>';
      return (
        '<div class="src-card ' + (isActive ? "active" : "") + '">' +
          '<div class="src-card-info">' +
            '<div class="src-card-name">' +
              '<span>' + esc(src.name) + '</span>' +
              kindBadge +
              (isActive ? '<span class="badge ok"><span class="dot"></span>当前使用中</span>' : '') +
            '</div>' +
            '<div class="src-card-url" title="' + esc(src.url) + '">' + esc(src.url) + '</div>' +
          '</div>' +
          '<div class="src-card-actions">' +
            (!isActive
              ? '<button class="btn btn-sm" data-use-src="' + esc(src.id) + '" type="button">使用</button>'
              : '') +
            (src.kind !== "official"
              ? '<button class="btn btn-sm btn-icon" data-edit-src="' + esc(src.id) + '" title="编辑此第三方源" type="button">' + SVG_UI.edit + '</button>' +
                '<button class="btn btn-sm btn-icon btn-danger" data-del-src="' + esc(src.id) + '" title="删除此第三方源" type="button">' + SVG_UI.trash + '</button>'
              : '') +
          '</div>' +
        '</div>'
      );
    })
    .join("");

  listEl.querySelectorAll("[data-use-src]").forEach((btn) => {
    btn.onclick = () => void switchActiveSource(btn.dataset.useSrc);
  });
  listEl.querySelectorAll("[data-edit-src]").forEach((btn) => {
    btn.onclick = () => {
      const target = state.sources.find((s) => s.id === btn.dataset.editSrc);
      if (!target) return;
      state.editingSourceId = target.id;
      $("srcFormTitle").textContent = "编辑第三方源：" + target.name;
      $("srcNameInput").value = target.name;
      $("srcUrlInput").value = target.url;
      $("srcKindSelect").value = target.kind === "proxy" ? "proxy" : "mirror";
      $("srcSaveBtn").textContent = "保存修改";
      $("srcCancelEditBtn").style.display = "inline-flex";
      $("srcNameInput").focus();
    };
  });
  listEl.querySelectorAll("[data-del-src]").forEach((btn) => {
    btn.onclick = async () => {
      const id = btn.dataset.delSrc;
      const removed = state.sources.find((s) => s.id === id);
      const confirmed = await openConfirmDialog({
        title: "确认删除下载源",
        message: "确定要删除第三方下载源「" + (removed?.name || id) + "」吗？删除后将无法自动恢复。",
        detail: removed?.url || "",
        confirmText: "确认删除",
        danger: true,
      });
      if (!confirmed) return;
      state.sources = state.sources.filter((s) => s.id !== id);
      if (state.activeSourceId === id) {
        state.activeSourceId = state.sources[0]?.id || "official";
      }
      await invalidateSourceCache(id);
      syncSourceSelectors();
      await persistSources();
      renderSourceModalList();
      toast("已删除第三方源「" + (removed?.name || id) + "」");
    };
  });
}

async function handleSaveSourceForm() {
  const name = $("srcNameInput").value.trim();
  const url = $("srcUrlInput").value.trim();
  const kind = $("srcKindSelect").value === "proxy" ? "proxy" : "mirror";
  if (!name) {
    toast("请填写第三方源名称");
    $("srcNameInput").focus();
    return;
  }
  if (!/^https?:\/\/.+/i.test(url)) {
    toast("请填写有效的 http:// 或 https:// 源地址");
    $("srcUrlInput").focus();
    return;
  }
  if (state.editingSourceId) {
    state.sources = state.sources.map((s) =>
      s.id === state.editingSourceId
        ? { ...s, name, url, kind, preset: s.url === url ? s.preset : "custom" }
        : s
    );
    await invalidateSourceCache(state.editingSourceId);
    syncSourceSelectors();
    await persistSources();
    toast("已更新第三方源「" + name + "」");
    resetSourceForm();
    renderSourceModalList();
    if (state.drawerOpen && state.managingRuntimeId) {
      const rt = getMergedEnvs().find((r) => r.id === state.managingRuntimeId);
      if (rt) void loadDrawerVersions(rt, true);
    }
  } else {
    const newId = "third-" + Date.now();
    state.sources.push({
      id: newId,
      name,
      kind,
      preset: "custom",
      url,
      builtin: false,
    });
    state.activeSourceId = newId;
    syncSourceSelectors();
    await persistSources();
    toast("已添加并启用第三方源「" + name + "」");
    resetSourceForm();
    renderSourceModalList();
    if (state.drawerOpen && state.managingRuntimeId) {
      const rt = getMergedEnvs().find((r) => r.id === state.managingRuntimeId);
      if (rt) void loadDrawerVersions(rt, true);
    }
  }
}

async function handleResetDefaultSources() {
  const confirmed = await openConfirmDialog({
    title: "恢复默认下载源",
    message: "确定要恢复默认源列表吗？这将清空你手动添加或编辑的第三方源配置。",
    confirmText: "确认恢复",
    danger: true,
  });
  if (!confirmed) return;
  state.sources = DEFAULT_DOWNLOAD_SOURCES.map((s) => ({ ...s }));
  state.activeSourceId = "huaweicloud";
  await invalidateSourceCache(null);
  syncSourceSelectors();
  await persistSources();
  resetSourceForm();
  renderSourceModalList();
  toast("已恢复默认官方源与第三方镜像源");
}
