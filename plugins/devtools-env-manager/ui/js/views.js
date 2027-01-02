function renderSidebar() {
  const counts = { "全部": ENV_CATALOG.length };
  for (const c of CATEGORY_ORDER) {
    counts[c] = ENV_CATALOG.filter((e) => e.category === c).length;
  }
  const items = [
    { key: "全部", label: "全部环境" },
    ...CATEGORY_ORDER.map((c) => ({ key: c, label: c })),
  ];
  $("envNavList").innerHTML = items
    .map((it) => {
      const active = state.tab === "runtimes" && state.selectedCat === it.key;
      return (
        '<button class="nav-item ' + (active ? "active" : "") + '" data-cat="' + esc(it.key) + '" type="button">' +
          '<span class="nav-item-left">' +
            (CATEGORY_SVG[it.key] || "") +
            '<span class="nav-item-label">' + esc(it.label) + '</span>' +
          '</span>' +
          '<span class="nav-badge">' + counts[it.key] + '</span>' +
        '</button>'
      );
    })
    .join("");
  $("envNavList").querySelectorAll("[data-cat]").forEach((btn) => {
    btn.onclick = () => selectCategory(btn.dataset.cat);
  });
  $("servicesNavBtn").classList.toggle("active", state.tab === "services");
  syncSourceSelectors();
}

function renderEnvCard(r) {
  const pendingFirstScan = !state.runtimesData && state.scanningRuntimes;
  return (
    '<div class="env-card" data-manage="' + esc(r.id) + '" role="button" tabindex="0">' +
      '<div class="logo-tile">' + logoImg(r.id, r.name) + '</div>' +
      '<div class="env-info">' +
        '<div class="env-name">' + esc(r.name) + '</div>' +
        (r.version
          ? '<div style="display:flex;align-items:center;gap:6px;min-width:0;">' +
              '<div class="ver-pill"><span class="ver-dot"></span><span class="ver-pill-text">' + esc(r.version) + '</span></div>' +
              (r.versionCount > 1 ? '<span style="font-size:11px;color:var(--dt-subtle);white-space:nowrap;">+' + (r.versionCount - 1) + '</span>' : '') +
            '</div>'
          : '<div class="ver-none">' + (pendingFirstScan ? '检测中...' : '暂无版本') + '</div>') +
      '</div>' +
      '<button class="manage-btn" data-manage="' + esc(r.id) + '" type="button"><span>管理版本</span>' + SVG_UI.chevronRight + '</button>' +
    '</div>'
  );
}

function render() {
  renderSidebar();
  const q = state.query.trim().toLowerCase();
  const panel = $("panel");
  const searchBox = $("searchBox");

  if (state.tab === "runtimes" && state.managingRuntimeId) {
    const all = getMergedEnvs();
    const rt = all.find((r) => r.id === state.managingRuntimeId);
    if (!rt) {
      state.managingRuntimeId = null;
      return render();
    }
    searchBox.style.display = "none";
    $("topbarLeft").innerHTML =
      '<button id="backToListBtn" class="btn btn-sm" type="button">' + SVG_UI.arrowLeft + '<span>返回</span></button>' +
      '<div class="detail-breadcrumb">' +
        '<span id="crumbRootBtn" class="detail-crumb-root">' + esc(rt.category) + '</span>' +
        '<span class="detail-crumb-sep">' + SVG_UI.chevronRight + '</span>' +
        '<h1 class="topbar-title">' + esc(rt.name) + '</h1>' +
      '</div>';
    const goBackToList = () => {
      state.managingRuntimeId = null;
      closeDrawer();
      render();
    };
    $("backToListBtn").onclick = goBackToList;
    $("crumbRootBtn").onclick = goBackToList;

    const managedList = state.managedVersions?.versions || [];
    const hasSystemOnly = rt.version && !managedList.some((m) => sanitizeVersion(m.version) === rt.version);
    const rows = [
      ...managedList.map((m) => ({
        version: sanitizeVersion(m.version) || m.version,
        rawVersion: m.version,
        active: Boolean(m.active),
        managed: Boolean(m.managed),
        source: m.source || "本机安装",
        dir: m.dir || "",
        binDir: m.binDir || "",
      })),
      ...(hasSystemOnly ? [{ version: rt.version, rawVersion: rt.version, active: true, managed: false, source: "系统 PATH", dir: "", binDir: "" }] : []),
    ].sort((a, b) => {
      if (a.active !== b.active) return a.active ? -1 : 1;
      return compareSemverDesc(a.version, b.version);
    });

    const activeVerText = rows.find((r) => r.active)?.version || rt.version || "";

    panel.innerHTML =
      '<div class="detail-wrap">' +
        '<section class="detail-hero">' +
          '<div class="detail-hero-left">' +
            '<div class="logo-tile logo-tile-xl">' + logoImg(rt.id, rt.name) + '</div>' +
            '<div class="detail-hero-info">' +
              '<div class="detail-title-row">' +
                '<span class="detail-title">' + esc(rt.name) + '</span>' +
                '<span class="detail-cat">' + esc(rt.category) + '</span>' +
              '</div>' +
              '<div class="detail-metrics">' +
                (activeVerText
                  ? '<span class="ver-pill"><span class="ver-dot"></span><span class="ver-pill-text">当前 ' + esc(activeVerText) + '</span></span>'
                  : '<span class="ver-none">暂未激活版本</span>') +
                '<span class="detail-metric-sep"></span>' +
                '<span class="detail-count-text">已安装 ' + rows.length + ' 个版本</span>' +
              '</div>' +
            '</div>' +
          '</div>' +
          '<div class="detail-hero-actions">' +
            '<button id="openEnvRootDirBtn" class="btn btn-hero-sec" type="button">' + SVG_UI.folder + '<span>托管目录</span></button>' +
            '<button id="openDownloadDrawerBtn" class="btn btn-primary btn-cta" type="button">' + SVG_UI.download + '<span>下载新版本</span></button>' +
          '</div>' +
        '</section>' +
        '<div id="detailActiveDownloadSlot">' +
          (state.activeDownload && state.activeDownload.envId === rt.id
            ? renderActiveDownloadCard(state.activeDownload)
            : '') +
        '</div>' +
        '<section class="ver-section">' +
          '<div class="ver-section-head">' +
            '<div class="ver-section-left">' +
              '<span class="ver-section-title">本地版本列表</span>' +
              '<span class="ver-section-count">' + rows.length + '</span>' +
              (state.scanningSingleEnv
                ? '<span class="badge run" style="font-weight:500;"><span class="spin" style="display:inline-flex;">' + SVG_UI.refresh + '</span>同步中</span>'
                : '') +
            '</div>' +
            (rows.length > 1
              ? '<span class="ver-section-hint">点击「设为当前」可一键切换全局默认版本</span>'
              : '') +
          '</div>' +
          (rows.length
            ? '<div class="ver-list">' +
                rows
                  .map((v, idx) => {
                    const swKey = rt.id + "@" + v.rawVersion + "@" + (v.binDir || "");
                    const isSwitching = state.switchingVerKey === swKey;
                    return (
                      '<div class="ver-item ' + (v.active ? 'is-active' : '') + '">' +
                        '<div class="ver-item-top">' +
                          '<div class="ver-item-main">' +
                            '<div class="ver-status-icon" aria-hidden="true">' + (v.active ? SVG_UI.checkCircle : SVG_UI.pkg) + '</div>' +
                            '<div class="ver-meta-col">' +
                              '<div class="ver-title-row">' +
                                '<span class="ver-num">' + esc(v.version) + '</span>' +
                                (v.active ? '<span class="badge ok"><span class="dot pulse"></span>当前生效</span>' : '') +
                              '</div>' +
                            '</div>' +
                          '</div>' +
                          '<div class="ver-item-actions">' +
                            (!v.active && (v.binDir || v.managed)
                              ? '<button class="btn-switch" data-act-idx="' + idx + '" ' + (state.switchingVerKey ? 'disabled' : '') + ' type="button">' +
                                  (isSwitching
                                    ? '<span class="spin" style="display:inline-flex;">' + SVG_UI.refresh + '</span><span>切换中...</span>'
                                    : (SVG_UI.check + '<span>设为当前</span>')) +
                                '</button>'
                              : '') +
                            (v.dir
                              ? '<button class="icon-act" data-dir-idx="' + idx + '" title="打开安装目录" aria-label="打开安装目录" type="button">' + SVG_UI.folder + '</button>'
                              : '') +
                            (v.managed
                              ? '<button class="icon-act danger" data-rm-idx="' + idx + '" title="删除此版本" aria-label="删除此版本" type="button">' + SVG_UI.trash + '</button>'
                              : '') +
                          '</div>' +
                        '</div>' +
                        (v.dir
                          ? '<div class="ver-item-foot">' +
                              '<div class="ver-path-row" data-dir-idx="' + idx + '" title="点击打开目录：' + esc(v.dir) + '">' +
                                SVG_UI.folderSm +
                                '<span class="ver-path-text">' + esc(v.dir) + '</span>' +
                              '</div>' +
                            '</div>'
                          : '') +
                      '</div>'
                    );
                  })
                  .join("") +
              '</div>'
            : '<div class="ver-empty">' +
                '<div class="ver-empty-icon">' + SVG_UI.pkg + '</div>' +
                '<div class="ver-empty-title">暂未检测到本地 ' + esc(rt.name) + ' 版本</div>' +
                '<div class="ver-empty-desc">可直接从镜像源一键下载并自动解压，或添加已有软件所在目录进行扫描</div>' +
                '<div class="ver-empty-actions">' +
                  '<button id="emptyDownloadBtn" class="btn btn-primary" type="button">' + SVG_UI.download + '<span>下载新版本</span></button>' +
                  '<button id="emptyScanDirsBtn" class="btn" type="button">' + SVG_UI.folder + '<span>配置扫描目录</span></button>' +
                '</div>' +
              '</div>') +
        '</section>' +
      '</div>';

    $("openEnvRootDirBtn").onclick = () => void handleOpenVersionDir(rt.id, "", "");
    $("openDownloadDrawerBtn").onclick = () => openDownloadDrawer(rt);
    if ($("emptyDownloadBtn")) $("emptyDownloadBtn").onclick = () => openDownloadDrawer(rt);
    if ($("emptyScanDirsBtn")) $("emptyScanDirsBtn").onclick = () => void openScanDirsModal();
    panel.querySelectorAll("[data-cancel-dl]").forEach((b) => {
      b.onclick = () => void handleCancelDownload();
    });
    panel.querySelectorAll("[data-act-idx]").forEach((b) => {
      b.onclick = () => {
        const vObj = rows[Number(b.dataset.actIdx)];
        if (vObj) void handleActivateVersion(rt, vObj);
      };
    });
    panel.querySelectorAll("[data-dir-idx]").forEach((b) => {
      b.onclick = () => {
        const vObj = rows[Number(b.dataset.dirIdx)];
        if (vObj) void handleOpenVersionDir(rt.id, vObj.rawVersion, vObj.dir);
      };
    });
    panel.querySelectorAll("[data-rm-idx]").forEach((b) => {
      b.onclick = () => {
        const vObj = rows[Number(b.dataset.rmIdx)];
        if (vObj) void handleRemoveVersion(rt, vObj);
      };
    });
    return;
  }

  searchBox.style.display = "flex";

  if (state.tab === "runtimes") {
    const titleText = state.selectedCat === "全部" ? "全部环境" : state.selectedCat;
    const all = getMergedEnvs();
    const list = all.filter((r) => {
      if (state.selectedCat !== "全部" && r.category !== state.selectedCat) return false;
      if (!q) return true;
      return (
        r.name.toLowerCase().includes(q) ||
        r.id.toLowerCase().includes(q) ||
        r.category.toLowerCase().includes(q) ||
        (r.version || "").toLowerCase().includes(q)
      );
    });
    $("topbarLeft").innerHTML =
      '<h1 class="topbar-title">' + esc(titleText) + '</h1>' +
      '<span class="topbar-pill">' + list.length + ' 项</span>' +
      (state.scanningRuntimes ? '<span class="topbar-pill" style="color:var(--dt-primary);display:inline-flex;align-items:center;gap:5px;"><span class="spin" style="display:inline-flex;">' + SVG_UI.refresh + '</span>同步本机版本</span>' : '');

    if (!list.length) {
      panel.innerHTML = '<div class="empty">暂无匹配的软件环境</div>';
      return;
    }

    if (state.selectedCat === "全部") {
      panel.innerHTML = CATEGORY_ORDER.map((cat) => {
        const group = list.filter((r) => r.category === cat);
        if (!group.length) return "";
        return (
          '<section class="section-group">' +
            '<div class="section-head">' +
              '<span class="section-title">' + (CATEGORY_SVG[cat] || "") + '<span>' + esc(cat) + '</span><span class="section-count">(' + group.length + ')</span></span>' +
              '<span class="section-line"></span>' +
            '</div>' +
            '<div class="grid">' + group.map(renderEnvCard).join("") + '</div>' +
          '</section>'
        );
      }).join("");
    } else {
      panel.innerHTML = '<div class="grid">' + list.map(renderEnvCard).join("") + '</div>';
    }

    panel.querySelectorAll("[data-manage]").forEach((el) => {
      el.onclick = (e) => {
        e.stopPropagation();
        void openManageView(el.dataset.manage);
      };
    });
  } else if (state.tab === "services") {
    const d = state.servicesData;
    if (!d) {
      $("topbarLeft").innerHTML = '<h1 class="topbar-title">本地服务</h1>';
      panel.innerHTML = '<div class="empty">正在探测本地服务状态...</div>';
      return;
    }
    const raw = (d.services || []).map((s) => {
      const normId = s.id === "postgresql" ? "pgsql" : s.id;
      const def = ENV_CATALOG.find((e) => e.id === normId);
      return def
        ? { ...s, id: def.id, name: def.name, category: def.category, version: sanitizeVersion(s.version) }
        : { ...s, version: sanitizeVersion(s.version) };
    });
    const all = raw.filter((s) => SERVICE_IDS.has(s.id));
    const list = all.filter((s) => {
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        (s.category || "").toLowerCase().includes(q) ||
        String(s.port).includes(q)
      );
    });
    $("topbarLeft").innerHTML =
      '<h1 class="topbar-title">本地服务</h1>' +
      '<span class="topbar-pill">' + list.length + ' 项</span>';

    if (!list.length) {
      panel.innerHTML = '<div class="empty">暂无匹配的本地服务</div>';
      return;
    }
    panel.innerHTML =
      '<div class="grid">' +
      list
        .map((s) => (
          '<div class="svc-card">' +
            '<div class="svc-top">' +
              '<div class="svc-left">' +
                '<div class="logo-tile">' + logoImg(s.id, s.name) + '</div>' +
                '<div style="min-width:0;">' +
                  '<div class="env-name">' + esc(s.name) + '</div>' +
                  '<div class="svc-meta">' + esc(s.category) + ' · 端口 ' + esc(s.port) + '</div>' +
                '</div>' +
              '</div>' +
              '<span class="badge ' + (s.running ? "run" : "off") + '">' +
                '<span class="dot ' + (s.running ? "pulse" : "") + '"></span>' +
                (s.running ? "运行中" : "未运行") +
              '</span>' +
            '</div>' +
            '<div class="svc-bottom">' +
              (s.version
                ? '<span class="ver-pill"><span class="ver-dot"></span><span class="ver-pill-text">' + esc(s.version) + '</span></span>'
                : '<span class="ver-none">暂无版本</span>') +
              '<div class="svc-actions">' +
                (s.running
                  ? '<button class="btn btn-sm btn-danger" data-op="stop" data-id="' + esc(s.id) + '" type="button">停止</button>' +
                    '<button class="btn btn-sm" data-op="restart" data-id="' + esc(s.id) + '" type="button">重启</button>'
                  : '<button class="btn btn-sm btn-ok" data-op="start" data-id="' + esc(s.id) + '" type="button">启动</button>') +
                '<button class="btn btn-sm" data-port="' + esc(s.port) + '" type="button">查端口</button>' +
              '</div>' +
            '</div>' +
          '</div>'
        ))
        .join("") +
      '</div>';

    panel.querySelectorAll("[data-op]").forEach((b) => {
      b.onclick = () => void controlService(b.dataset.id, b.dataset.op);
    });
    panel.querySelectorAll("[data-port]").forEach((b) => {
      b.onclick = () => window.DevToolsHost.openPlugin("devtools.ports", { query: b.dataset.port });
    });
  }
}
