// =========================================================================
// Dedicated Service Management Workspace (Database / Cache & MQ / Object Storage)
// =========================================================================

const SERVICE_PANEL_META = {
  mysql: {
    configFile: "my.ini",
    hasPassword: true,
    passwordTitle: "Root 账号密码",
    passwordBtnLabel: "设置 Root 密码",
    passwordHint: "服务运行中可直接在线修改 root@localhost 密码；未运行时将保存并在初始化/启动后自动应用。",
    hasUsername: false,
    hasCharset: true,
    hasInitData: true,
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 3306;
      const pwd = d.password || "";
      return [
        {
          label: "命令行连接 (CLI)",
          value: "mysql -h " + host + " -P " + port + " -u root" + (pwd ? " -p" : ""),
        },
        {
          label: "JDBC 连接串",
          value: "jdbc:mysql://" + host + ":" + port + "/?useSSL=false&characterEncoding=utf8",
        },
        {
          label: "URI 连接串",
          value: "mysql://root" + (pwd ? ":" + encodeURIComponent(pwd) : "") + "@" + host + ":" + port + "/",
        },
      ];
    },
  },
  pgsql: {
    configFile: "postgresql.conf",
    hasPassword: true,
    passwordTitle: "超级用户密码 (postgres)",
    passwordBtnLabel: "更新密码",
    passwordHint: "服务运行中将通过 psql 在线修改密码；未初始化时将在 initdb 初始化阶段自动生效。",
    hasUsername: true,
    usernameLabel: "超级用户名",
    hasInitData: true,
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 5432;
      const user = d.username || "postgres";
      const pwd = d.password || "";
      return [
        {
          label: "psql 命令行",
          value: "psql -h " + host + " -p " + port + " -U " + user + " -d postgres",
        },
        {
          label: "PostgreSQL URI",
          value: "postgresql://" + user + (pwd ? ":" + encodeURIComponent(pwd) : "") + "@" + host + ":" + port + "/postgres",
        },
      ];
    },
  },
  mongodb: {
    configFile: "mongod.conf",
    hasPassword: true,
    passwordTitle: "管理员凭据",
    passwordBtnLabel: "保存凭据",
    passwordHint: "开启访问鉴权（authorization: enabled）后，可使用此处凭据连接。",
    hasUsername: true,
    usernameLabel: "管理员账号",
    hasAuthToggle: true,
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 27017;
      const authPart = d.authEnabled && d.username
        ? (encodeURIComponent(d.username) + (d.password ? ":" + encodeURIComponent(d.password) : "") + "@")
        : "";
      return [
        {
          label: "MongoDB 连接 URI",
          value: "mongodb://" + authPart + host + ":" + port + "/",
        },
        {
          label: "mongosh 命令行",
          value: "mongosh \"mongodb://" + authPart + host + ":" + port + "/\"",
        },
      ];
    },
  },
  redis: {
    configFile: "redis.conf",
    hasPassword: true,
    passwordTitle: "访问密码 (requirepass)",
    passwordBtnLabel: "应用密码",
    passwordHint: "留空表示无密码；服务运行中将通过 CONFIG SET 实时更新并同步写入 redis.conf。",
    hasUsername: false,
    hasMaxMemory: true,
    hasAppendOnly: true,
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 6379;
      const pwd = d.password || "";
      return [
        {
          label: "redis-cli 命令行",
          value: "redis-cli -h " + host + " -p " + port + (pwd ? " -a \"" + pwd + "\"" : ""),
        },
        {
          label: "Redis URI",
          value: "redis://" + (pwd ? ":" + encodeURIComponent(pwd) + "@" : "") + host + ":" + port + "/0",
        },
      ];
    },
  },
  minio: {
    configFile: "minio.env",
    hasPassword: true,
    passwordTitle: "Root 账号与密钥",
    passwordBtnLabel: "保存账号密码",
    passwordHint: "对应 MINIO_ROOT_USER 与 MINIO_ROOT_PASSWORD（密码建议不少于 8 位），保存后重启服务生效。",
    hasUsername: true,
    usernameLabel: "Root 用户名 (Access Key)",
    hasConsolePort: true,
    consoleLabel: "打开 MinIO 控制台",
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 9000;
      const cport = d.consolePort || 9001;
      return [
        { label: "S3 API Endpoint", value: "http://" + host + ":" + port },
        { label: "Web 管理控制台", value: "http://" + host + ":" + cport },
        { label: "登录账号 / 密码", value: (d.username || "minioadmin") + " / " + (d.password || "minioadmin") },
      ];
    },
  },
  rabbitmq: {
    configFile: "service.conf",
    hasPassword: true,
    passwordTitle: "管理台账号与密码",
    passwordBtnLabel: "保存凭据",
    passwordHint: "默认账号密码通常为 guest / guest，可用于登录管理控制台。",
    hasUsername: true,
    usernameLabel: "管理员账号",
    hasConsolePort: true,
    consoleLabel: "打开 RabbitMQ 管理台",
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      const port = d.port || 5672;
      const cport = d.consolePort || 15672;
      const user = d.username || "guest";
      const pwd = d.password || "guest";
      return [
        { label: "AMQP 连接 URI", value: "amqp://" + user + ":" + pwd + "@" + host + ":" + port + "/" },
        { label: "Web 管理控制台", value: "http://" + host + ":" + cport },
      ];
    },
  },
  hbase: {
    configFile: "service.conf",
    hasPassword: false,
    hasConsolePort: true,
    consoleLabel: "打开 HBase Master UI",
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      return [
        { label: "HBase Master Web UI", value: "http://" + host + ":" + (d.consolePort || 16010) },
      ];
    },
  },
  spark: {
    configFile: "service.conf",
    hasPassword: false,
    hasConsolePort: true,
    consoleLabel: "打开 Spark Web UI",
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      return [
        { label: "Spark Master Web UI", value: "http://" + host + ":" + (d.consolePort || 8080) },
      ];
    },
  },
  hadoop: {
    configFile: "service.conf",
    hasPassword: false,
    hasConsolePort: true,
    consoleLabel: "打开 NameNode Web UI",
    buildConnections(d) {
      const host = d.bindHost === "0.0.0.0" ? "127.0.0.1" : (d.bindHost || "127.0.0.1");
      return [
        { label: "HDFS NameNode Web UI", value: "http://" + host + ":" + (d.consolePort || 9870) },
      ];
    },
  },
};

function getServiceInfo(envId) {
  const list = state.servicesData?.services || [];
  const found = list.find((s) => (s.id === "postgresql" ? "pgsql" : s.id) === envId);
  const cachedDetail = state.serviceDetailsCache[envId];
  const running = cachedDetail
    ? Boolean(cachedDetail.running)
    : Boolean(found?.running);
  const port = cachedDetail?.port || found?.port || 0;
  const consolePort = cachedDetail?.consolePort || found?.consolePort || 0;
  return { running, port, consolePort, found };
}

function getServiceConsoleUrl(envId, detail) {
  const meta = SERVICE_PANEL_META[envId];
  if (!meta?.hasConsolePort) return "";
  const host = detail?.bindHost === "0.0.0.0" ? "127.0.0.1" : (detail?.bindHost || "127.0.0.1");
  const cport = detail?.consolePort || (envId === "minio" ? 9001 : envId === "rabbitmq" ? 15672 : detail?.port || 8080);
  return "http://" + host + ":" + cport;
}

function renderServiceOverviewTab(rt, detail) {
  const meta = SERVICE_PANEL_META[rt.id] || SERVICE_PANEL_META.mysql;
  const d = detail || {
    port: getServiceInfo(rt.id).port || 3306,
    consolePort: getServiceInfo(rt.id).consolePort || 0,
    bindHost: "127.0.0.1",
    username: rt.id === "mysql" ? "root" : "",
    password: "",
    dataDir: "",
    charset: "utf8mb4",
    maxMemory: "512mb",
    authEnabled: false,
    appendonly: true,
    initialized: false,
    running: false,
  };
  const conns = meta.buildConnections ? meta.buildConnections(d) : [];
  const consoleUrl = getServiceConsoleUrl(rt.id, d);

  const pwdSection = meta.hasPassword
    ? '<div class="svc-pwd-box">' +
        '<div class="svc-pwd-head">' +
          '<span class="svc-pwd-title">' + SVG_UI.key + '<span>' + esc(meta.passwordTitle || "访问密码") + '</span></span>' +
          (d.password
            ? '<span class="badge ok">已配置</span>'
            : '<span class="badge off">未设密码</span>') +
        '</div>' +
        '<div class="svc-form-grid">' +
          (meta.hasUsername
            ? '<div class="svc-field">' +
                '<label class="svc-label">' + esc(meta.usernameLabel || "用户名") + '</label>' +
                '<input id="svcUsernameInput" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.username || "") + '" />' +
              '</div>'
            : '') +
          '<div class="svc-field ' + (meta.hasUsername ? '' : 'full') + '">' +
            '<label class="svc-label">' + (meta.hasUsername ? '密码' : '新密码') + '</label>' +
            '<div class="svc-input-group">' +
              '<input id="svcPasswordInput" type="' + (state.pwdVisible ? 'text' : 'password') + '" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.password || "") + '" placeholder="输入要设置的密码（留空表示空密码）" />' +
              '<button id="svcTogglePwdBtn" class="icon-act" title="显示/隐藏密码" type="button">' + SVG_UI.eye + '</button>' +
              '<button id="svcApplyPwdBtn" class="btn btn-sm btn-primary" type="button">' + esc(meta.passwordBtnLabel || "应用密码") + '</button>' +
            '</div>' +
          '</div>' +
        '</div>' +
        '<div class="src-form-hint">' + esc(meta.passwordHint || "") + '</div>' +
      '</div>'
    : '';

  return (
    '<div class="svc-workspace-grid">' +
      '<div class="svc-panel-card">' +
        '<div class="svc-panel-head">' +
          '<span class="svc-panel-title">' + SVG_UI.sliders + '<span>' + esc(rt.name) + ' 专属配置</span></span>' +
          '<span class="svc-panel-sub">' + esc(meta.configFile || "service.conf") + '</span>' +
        '</div>' +
        pwdSection +
        '<div class="svc-form-grid">' +
          '<div class="svc-field">' +
            '<label class="svc-label"><span>服务端口</span></label>' +
            '<input id="svcPortInput" type="number" min="1" max="65535" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.port || "") + '" />' +
          '</div>' +
          (meta.hasCharset
            ? '<div class="svc-field">' +
                '<label class="svc-label"><span>默认字符集</span></label>' +
                '<select id="svcCharsetSelect" class="field-select">' +
                  '<option value="utf8mb4" ' + (d.charset === "utf8mb4" || !d.charset ? "selected" : "") + '>utf8mb4（推荐）</option>' +
                  '<option value="utf8" ' + (d.charset === "utf8" ? "selected" : "") + '>utf8</option>' +
                  '<option value="gbk" ' + (d.charset === "gbk" ? "selected" : "") + '>gbk</option>' +
                '</select>' +
              '</div>'
            : '') +
          (meta.hasConsolePort
            ? '<div class="svc-field">' +
                '<label class="svc-label"><span>Web 控制台端口</span></label>' +
                '<input id="svcConsolePortInput" type="number" min="1" max="65535" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.consolePort || "") + '" />' +
              '</div>'
            : '<div class="svc-field ' + (meta.hasCharset ? 'full' : '') + '">' +
                '<label class="svc-label"><span>绑定地址</span></label>' +
                '<select id="svcBindHostSelect" class="field-select">' +
                  '<option value="127.0.0.1" ' + (d.bindHost !== "0.0.0.0" ? "selected" : "") + '>127.0.0.1（仅本机访问）</option>' +
                  '<option value="0.0.0.0" ' + (d.bindHost === "0.0.0.0" ? "selected" : "") + '>0.0.0.0（允许局域网访问）</option>' +
                '</select>' +
              '</div>') +
          (meta.hasMaxMemory
            ? '<div class="svc-field">' +
                '<label class="svc-label"><span>最大内存限制 (maxmemory)</span></label>' +
                '<input id="svcMaxMemInput" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.maxMemory || "") + '" placeholder="如 512mb、1gb（留空不限）" />' +
              '</div>'
            : '') +
          (meta.hasAppendOnly
            ? '<div class="svc-field full">' +
                '<div class="svc-check-row">' +
                  '<div><div class="svc-check-text">开启 AOF 持久化 (appendonly)</div><div class="svc-check-hint">每次写操作追加日志，重启后保留缓存数据</div></div>' +
                  '<button id="svcAppendOnlySwitch" class="svc-switch ' + (d.appendonly ? "on" : "") + '" type="button" role="switch" aria-checked="' + (d.appendonly ? "true" : "false") + '"><span class="svc-switch-thumb"></span></button>' +
                '</div>' +
              '</div>'
            : '') +
          (meta.hasAuthToggle
            ? '<div class="svc-field full">' +
                '<div class="svc-check-row">' +
                  '<div><div class="svc-check-text">开启访问鉴权 (authorization)</div><div class="svc-check-hint">启用后客户端需使用管理员账号密码认证连接</div></div>' +
                  '<button id="svcAuthSwitch" class="svc-switch ' + (d.authEnabled ? "on" : "") + '" type="button" role="switch" aria-checked="' + (d.authEnabled ? "true" : "false") + '"><span class="svc-switch-thumb"></span></button>' +
                '</div>' +
              '</div>'
            : '') +
          '<div class="svc-field full">' +
            '<label class="svc-label">' +
              '<span>数据存储目录</span>' +
              (meta.hasInitData
                ? (d.initialized
                    ? '<span style="color:#059669;font-size:11px;font-weight:600;">已初始化</span>'
                    : '<span style="color:#D97706;font-size:11px;font-weight:600;">尚未初始化（启动时自动初始化）</span>')
                : '') +
            '</label>' +
            '<div class="svc-input-group">' +
              '<input id="svcDataDirInput" class="field-input" style="font-family:ui-monospace,monospace;" value="' + esc(d.dataDir || "") + '" />' +
              '<button id="svcPickDataDirBtn" class="btn btn-sm" type="button">选择</button>' +
              '<button id="svcOpenDataDirBtn" class="btn btn-sm btn-icon" title="打开数据目录" type="button">' + SVG_UI.folder + '</button>' +
            '</div>' +
          '</div>' +
        '</div>' +
        '<div class="svc-form-actions">' +
          '<div>' +
            (meta.hasInitData
              ? '<button id="svcInitDataBtn" class="btn btn-sm" type="button">初始化数据目录</button>'
              : '') +
          '</div>' +
          '<div style="display:flex;gap:8px;">' +
            '<button id="svcSaveCfgBtn" class="btn btn-sm btn-primary" type="button">保存配置</button>' +
          '</div>' +
        '</div>' +
      '</div>' +

      '<div class="svc-panel-card">' +
        '<div class="svc-panel-head">' +
          '<span class="svc-panel-title">' + SVG_UI.terminal + '<span>快速连接与运维</span></span>' +
          '<span class="svc-panel-sub">一键复制</span>' +
        '</div>' +
        '<div class="conn-list">' +
          conns
            .map((c, idx) => {
              const displayVal = (!state.pwdVisible && d.password)
                ? String(c.value).split(encodeURIComponent(d.password)).join("••••••").split(d.password).join("••••••")
                : c.value;
              return (
                '<div class="conn-item">' +
                  '<div class="conn-item-head">' +
                    '<span>' + esc(c.label) + '</span>' +
                    '<button class="link-btn" data-copy-conn="' + idx + '" type="button">' + SVG_UI.copy + '<span>复制</span></button>' +
                  '</div>' +
                  '<div class="conn-code">' + esc(displayVal) + '</div>' +
                '</div>'
              );
            })
            .join("") +
        '</div>' +
        '<div class="quick-actions-grid">' +
          (consoleUrl
            ? '<button id="svcQuickConsoleBtn" class="quick-act-btn" type="button">' + SVG_UI.globe + '<span>' + esc(meta.consoleLabel || "打开控制台") + '</span></button>'
            : '') +
          '<button id="svcCheckPortBtn" class="quick-act-btn" type="button">' + SVG_UI.external + '<span>查看端口 :' + esc(d.port || "-") + '</span></button>' +
          '<button id="svcOpenConfDirBtn" class="quick-act-btn" type="button">' + SVG_UI.folder + '<span>配置目录</span></button>' +
          '<button id="svcJumpLogsBtn" class="quick-act-btn" type="button">' + SVG_UI.terminal + '<span>查看运行日志</span></button>' +
        '</div>' +
      '</div>' +
    '</div>'
  );
}

function renderServiceConfigTab(rt, detail) {
  const meta = SERVICE_PANEL_META[rt.id] || {};
  const confPath = detail?.configPath || "";
  const content = detail?.configContent || "";
  return (
    '<div class="svc-panel-card">' +
      '<div class="svc-panel-head">' +
        '<div>' +
          '<div class="svc-panel-title">' + SVG_UI.fileCode + '<span>' + esc(meta.configFile || "配置文件") + '</span></div>' +
          (confPath ? '<div class="svc-panel-sub" style="margin-top:3px;font-family:ui-monospace,monospace;">' + esc(confPath) + '</div>' : '') +
        '</div>' +
        '<div style="display:flex;gap:8px;">' +
          '<button id="svcOpenRawConfDirBtn" class="btn btn-sm" type="button">' + SVG_UI.folder + '<span>所在目录</span></button>' +
          '<button id="svcSaveRawConfBtn" class="btn btn-sm btn-primary" type="button">保存配置</button>' +
          '<button id="svcSaveRestartConfBtn" class="btn btn-sm btn-ok" type="button">保存并重启</button>' +
        '</div>' +
      '</div>' +
      '<textarea id="svcRawConfigEditor" class="code-editor" spellcheck="false">' + esc(content) + '</textarea>' +
    '</div>'
  );
}

function renderServiceLogsTab(rt, detail) {
  const logTail = detail?.logTail || "";
  const logPath = detail?.logPath || "";
  return (
    '<div class="svc-panel-card">' +
      '<div class="svc-panel-head">' +
        '<div>' +
          '<div class="svc-panel-title">' + SVG_UI.terminal + '<span>' + esc(rt.name) + ' 运行日志</span></div>' +
          (logPath ? '<div class="svc-panel-sub" style="margin-top:3px;font-family:ui-monospace,monospace;">' + esc(logPath) + '</div>' : '') +
        '</div>' +
        '<div style="display:flex;gap:8px;">' +
          '<button id="svcRefreshLogBtn" class="btn btn-sm" type="button">' + SVG_UI.refresh + '<span>刷新</span></button>' +
          '<button id="svcClearLogBtn" class="btn btn-sm btn-danger" type="button">' + SVG_UI.trash + '<span>清空</span></button>' +
        '</div>' +
      '</div>' +
      '<pre id="svcLogViewer" class="log-viewer">' + esc(logTail || "暂无运行日志（通过工具箱启动服务后日志将实时输出在此处）") + '</pre>' +
    '</div>'
  );
}

function bindServiceWorkspaceEvents(panel, rt, detail) {
  const meta = SERVICE_PANEL_META[rt.id] || {};
  const d = detail || {};
  const conns = meta.buildConnections ? meta.buildConnections(d) : [];

  panel.querySelectorAll("[data-detail-tab]").forEach((btn) => {
    btn.onclick = () => {
      state.detailSubTab = btn.dataset.detailTab;
      render();
      if (state.detailSubTab === "logs") {
        void refreshServiceDetail(rt.id);
      }
    };
  });

  if ($("svcHeroStartBtn")) $("svcHeroStartBtn").onclick = () => void handleServiceAction(rt.id, "start");
  if ($("svcHeroStopBtn")) $("svcHeroStopBtn").onclick = () => void handleServiceAction(rt.id, "stop");
  if ($("svcHeroRestartBtn")) $("svcHeroRestartBtn").onclick = () => void handleServiceAction(rt.id, "restart");
  if ($("svcHeroConsoleBtn")) {
    $("svcHeroConsoleBtn").onclick = () => {
      const url = getServiceConsoleUrl(rt.id, d);
      if (url) window.open(url, "_blank", "noopener,noreferrer");
    };
  }

  // Overview tab bindings
  if ($("svcTogglePwdBtn")) {
    $("svcTogglePwdBtn").onclick = () => {
      state.pwdVisible = !state.pwdVisible;
      render();
    };
  }
  if ($("svcApplyPwdBtn")) {
    $("svcApplyPwdBtn").onclick = async () => {
      const btn = $("svcApplyPwdBtn");
      const newPassword = $("svcPasswordInput")?.value ?? "";
      const username = $("svcUsernameInput")?.value?.trim() || d.username || "";
      btn.disabled = true;
      const orig = btn.textContent;
      btn.textContent = "应用中...";
      try {
        const res = await callRust("set_service_password", {
          serviceId: rt.id,
          oldPassword: d.password || "",
          newPassword,
          username,
        });
        toast(res?.message || "密码已更新");
        await refreshServiceDetail(rt.id);
      } catch (e) {
        showBanner("设置密码失败：" + (e?.message || e), "err");
      } finally {
        btn.disabled = false;
        btn.textContent = orig;
      }
    };
  }

  let appendOnlyVal = Boolean(d.appendonly);
  let authEnabledVal = Boolean(d.authEnabled);
  if ($("svcAppendOnlySwitch")) {
    $("svcAppendOnlySwitch").onclick = () => {
      appendOnlyVal = !appendOnlyVal;
      $("svcAppendOnlySwitch").classList.toggle("on", appendOnlyVal);
      $("svcAppendOnlySwitch").setAttribute("aria-checked", appendOnlyVal ? "true" : "false");
    };
  }
  if ($("svcAuthSwitch")) {
    $("svcAuthSwitch").onclick = () => {
      authEnabledVal = !authEnabledVal;
      $("svcAuthSwitch").classList.toggle("on", authEnabledVal);
      $("svcAuthSwitch").setAttribute("aria-checked", authEnabledVal ? "true" : "false");
    };
  }

  if ($("svcPickDataDirBtn")) {
    $("svcPickDataDirBtn").onclick = async () => {
      try {
        const res = await callRust("pick_directory", { initialDir: $("svcDataDirInput")?.value || "" });
        if (res && !res.cancelled && res.path && $("svcDataDirInput")) {
          $("svcDataDirInput").value = res.path;
        }
      } catch (e) {
        showBanner("选择数据目录失败：" + (e?.message || e), "err");
      }
    };
  }
  if ($("svcOpenDataDirBtn")) {
    $("svcOpenDataDirBtn").onclick = () => {
      const dir = $("svcDataDirInput")?.value?.trim() || d.dataDir || "";
      if (dir) void handleOpenVersionDir(rt.id, "", dir);
    };
  }
  if ($("svcInitDataBtn")) {
    $("svcInitDataBtn").onclick = async () => {
      const btn = $("svcInitDataBtn");
      btn.disabled = true;
      btn.textContent = "初始化中...";
      try {
        const res = await callRust("init_service_data", { serviceId: rt.id });
        toast(res?.message || "数据目录初始化完成");
        await refreshServiceDetail(rt.id);
      } catch (e) {
        showBanner("初始化失败：" + (e?.message || e), "err");
      } finally {
        btn.disabled = false;
        btn.textContent = "初始化数据目录";
      }
    };
  }
  if ($("svcSaveCfgBtn")) {
    $("svcSaveCfgBtn").onclick = async () => {
      const payload = {
        serviceId: rt.id,
        port: $("svcPortInput")?.value || String(d.port || ""),
        consolePort: $("svcConsolePortInput")?.value || String(d.consolePort || 0),
        bindHost: $("svcBindHostSelect")?.value || d.bindHost || "127.0.0.1",
        username: $("svcUsernameInput")?.value ?? d.username ?? "",
        password: $("svcPasswordInput")?.value ?? d.password ?? "",
        dataDir: $("svcDataDirInput")?.value?.trim() || d.dataDir || "",
        charset: $("svcCharsetSelect")?.value || d.charset || "",
        maxMemory: $("svcMaxMemInput")?.value?.trim() ?? d.maxMemory ?? "",
        authEnabled: authEnabledVal ? "true" : "false",
        appendonly: appendOnlyVal ? "true" : "false",
      };
      try {
        const res = await callRust("save_service_config", payload);
        toast(res?.message || "配置已保存");
        await refreshServiceDetail(rt.id);
        void refreshServicesQuietly();
      } catch (e) {
        showBanner("保存配置失败：" + (e?.message || e), "err");
      }
    };
  }

  panel.querySelectorAll("[data-copy-conn]").forEach((btn) => {
    btn.onclick = async () => {
      const item = conns[Number(btn.dataset.copyConn)];
      if (!item?.value) return;
      try {
        if (window.DevToolsHost?.copyText) await window.DevToolsHost.copyText(item.value);
        else await navigator.clipboard.writeText(item.value);
        toast("已复制：" + item.label);
      } catch (_) {
        toast("复制失败，请手动选中复制");
      }
    };
  });
  if ($("svcQuickConsoleBtn")) {
    $("svcQuickConsoleBtn").onclick = () => {
      const url = getServiceConsoleUrl(rt.id, d);
      if (url) window.open(url, "_blank", "noopener,noreferrer");
    };
  }
  if ($("svcCheckPortBtn")) {
    $("svcCheckPortBtn").onclick = () => {
      window.DevToolsHost.openPlugin("devtools.ports", { query: String(d.port || "") });
    };
  }
  if ($("svcOpenConfDirBtn")) {
    $("svcOpenConfDirBtn").onclick = () => {
      const p = d.configPath ? d.configPath.replace(/[\\/][^\\/]+$/, "") : "";
      if (p) void handleOpenVersionDir(rt.id, "", p);
    };
  }
  if ($("svcJumpLogsBtn")) {
    $("svcJumpLogsBtn").onclick = () => {
      state.detailSubTab = "logs";
      render();
      void refreshServiceDetail(rt.id);
    };
  }

  // Config tab bindings
  if ($("svcOpenRawConfDirBtn")) {
    $("svcOpenRawConfDirBtn").onclick = () => {
      const p = d.configPath ? d.configPath.replace(/[\\/][^\\/]+$/, "") : "";
      if (p) void handleOpenVersionDir(rt.id, "", p);
    };
  }
  if ($("svcSaveRawConfBtn")) {
    $("svcSaveRawConfBtn").onclick = async () => {
      try {
        const res = await callRust("save_service_raw_config", {
          serviceId: rt.id,
          content: $("svcRawConfigEditor")?.value || "",
        });
        toast(res?.message || "配置文件已保存");
        await refreshServiceDetail(rt.id);
      } catch (e) {
        showBanner("保存配置文件失败：" + (e?.message || e), "err");
      }
    };
  }
  if ($("svcSaveRestartConfBtn")) {
    $("svcSaveRestartConfBtn").onclick = async () => {
      try {
        await callRust("save_service_raw_config", {
          serviceId: rt.id,
          content: $("svcRawConfigEditor")?.value || "",
        });
        await handleServiceAction(rt.id, "restart");
      } catch (e) {
        showBanner("保存并重启失败：" + (e?.message || e), "err");
      }
    };
  }

  // Logs tab bindings
  if ($("svcRefreshLogBtn")) {
    $("svcRefreshLogBtn").onclick = async () => {
      await refreshServiceDetail(rt.id);
      toast("日志已刷新");
    };
  }
  if ($("svcClearLogBtn")) {
    $("svcClearLogBtn").onclick = async () => {
      try {
        await callRust("clear_service_logs", { serviceId: rt.id });
        await refreshServiceDetail(rt.id);
        toast("已清空运行日志");
      } catch (e) {
        showBanner("清空日志失败：" + (e?.message || e), "err");
      }
    };
  }
}
