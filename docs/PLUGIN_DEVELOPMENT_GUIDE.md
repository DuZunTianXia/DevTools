# 工具箱插件开发完整手册（Manifest v2 · 纯插件微内核规范）

> 本手册为工具箱插件开发的**唯一权威、自包含规范**。主程序仅作为轻量级纯插件微内核宿主，不含任何具体工具业务逻辑；所有功能（包括官方内置工具）均以独立插件形式运行。将本文件直接喂给任意 AI Agent，即可从零开发、配置、调试并交付完整的高性能插件。

## 1. 架构总览与统一应用数据目录

工具箱采用 **Rust 纯微内核宿主 + Manifest v2 自由插件体系**。一切应用数据、开发文档、官方内置插件与用户自定义插件全部统一存放在应用数据目录中：

- Windows：`%LOCALAPPDATA%\DevTools\`
- macOS：`~/Library/Application Support/DevTools/`
- Linux：`~/.local/share/DevTools/`

### 应用数据目录结构

```text
<AppData>/DevTools/
├── plugins/                              # 所有插件统一存放于此（官方插件自动释放 + 用户插件）
│   ├── devtools-env-manager/             # 官方插件：软件环境管理（Rust 常驻后端 + UI）
│   ├── devtools-ports/                   # 官方插件：端口检测与进程管理（Rust 常驻后端 + UI）
│   ├── devtools-api-debug/               # 官方插件：API 接口调试（Rust 常驻后端 + UI）
│   ├── devtools-db-assistant/            # 官方插件：数据库与 Redis 助手（Rust 常驻后端 + UI）
│   └── my-custom-plugin/                 # 你的自定义插件
├── docs/
│   └── PLUGIN_DEVELOPMENT_GUIDE.md       # 本文档本地副本（可一键复制路径喂给 AI Agent）
├── plugin_settings/                      # 各插件配置页持久化 JSON
├── plugin_storage/                       # 各插件隔离 KV 本地存储
└── plugins_state.json                    # 插件启用/禁用状态
```

### 标准插件目录结构

```text
my-plugin/
├── plugin.json          # [必填] Manifest v2 清单文件
├── ui/                  # [可选] 独立前端沙箱 UI（ui_tool / hybrid）
│   ├── index.html       # 入口 HTML，宿主会自动内联同目录相对路径的 CSS / JS / 图片
│   ├── style.css
│   ├── app.js
│   └── logo.png
├── Cargo.toml           # [可选] Rust 原生插件工程（首次调用或源码变更自动 cargo build --release）
├── src/main.rs          # [可选] Rust 常驻 JSON-RPC 2.0 后端
└── worker.py / main.js  # [可选] Python / Node.js / Go / Zig / C++ / Shell 等任意语言后端
```

## 2. 插件类型选型（完全自由）

| 类型 (`kind`) | 适用场景 | 性能与自由度 | 必备字段 |
| :--- | :--- | :--- | :--- |
| `hybrid` | **最推荐**：既有独立可视化界面，又有独立后端进程（Rust/Go/Python/Node 等） | 前端通过 `DevToolsHost.invokeBackend()` 直连自身后端，后端可使用任意语言、任意依赖库、访问网络/数据库/系统 API | `ui.entry` + `entryCommand(s)` + `actions` |
| `ui_tool` | 纯前端交互工具（表单、可视化、文本转换、本地文件处理） | 独立沙箱 `iframe`，支持本地 CSS/JS/图片自动内联 + `DevToolsHost.fs` / `storage` / `exec` / 跨插件联动 | `ui.entry` |
| `rpc_tool` | 无界面的高性能计算/命令行/自动化能力，供运行台或其他插件联动调用 | 开启 `persistent: true` 常驻进程池后，Rust 原生往返延迟 `< 1ms` | `entryCommand(s)` + `actions` |

## 3. `plugin.json` Manifest v2 完整字段字典

```json
{
  "manifestVersion": 2,
  "id": "com.yourname.hash-engine",
  "name": "高性能哈希引擎",
  "version": "1.0.0",
  "description": "基于 Rust 常驻进程池的高速文件与文本哈希计算工具",
  "author": "YourName",
  "kind": "hybrid",
  "category": "效率工具",
  "icon": "⚡",
  "navLabel": "哈希引擎",
  "order": 120,
  "platforms": ["windows", "macos", "linux"],
  "tags": ["rust", "hash", "crypto"],
  "openSource": true,
  "distribution": "source",
  "repoUrl": "https://github.com/yourname/hash-engine",
  "homepage": "https://yourname.github.io/hash-engine",
  "persistent": true,
  "ui": {
    "entry": "ui/index.html",
    "mode": "sandbox_iframe"
  },
  "entryCommands": {
    "windows": ["target/release/hash-engine.exe"],
    "macos": ["target/release/hash-engine"],
    "linux": ["target/release/hash-engine"]
  },
  "permissions": [
    "rpc:stdio",
    "storage:local",
    "fs:read",
    "plugins:discover",
    "plugins:call",
    "nav:open",
    "events:bus"
  ],
  "actions": [
    {
      "id": "hash_text",
      "name": "计算哈希",
      "description": "对输入文本执行高速哈希计算",
      "inputPlaceholder": "{\"text\":\"hello\"}"
    }
  ],
  "settingsSchema": [
    {
      "key": "algorithm",
      "label": "默认哈希算法",
      "type": "select",
      "default": "fnv64",
      "options": [
        { "label": "FNV-1a 64-bit", "value": "fnv64" },
        { "label": "SHA-256", "value": "sha256" }
      ],
      "description": "未指定算法时默认使用的哈希模式"
    }
  ]
}
```

### 字段说明

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| :--- | :--- | :--- | :--- | :--- |
| `manifestVersion` | `number` | 否 | `2` | 固定填 `2` |
| `id` | `string` | **是** | - | 全局唯一标识（如 `ext.my-tool` 或反向域名） |
| `name` | `string` | **是** | - | 插件中心卡片与标题展示名称 |
| `version` | `string` | 否 | `"1.0.0"` | 语义化版本号 |
| `description` | `string` | 否 | `""` | 插件功能简介 |
| `author` | `string` | 否 | `"Community"` | 作者或组织名 |
| `kind` | `string` | 否 | `"rpc_tool"` | `"hybrid"` / `"ui_tool"` / `"rpc_tool"` |
| `category` | `string` | 否 | `"扩展工具"` | 任意自定义分类标签 |
| `icon` | `string` | 否 | `"puzzle"` | 支持内置图标名（`grid` / `network` / `send` / `database` / `terminal` / `code` / `wrench` / `puzzle`），**也支持直接填任意 Emoji 或字符（如 `"⚡"`、`"🚀"`、`"🎨"`）** |
| `navLabel` | `string` | 否 | `null` | 主界面导航栏短名称（仅当有 `ui.entry` 时显示在导航栏） |
| `order` | `number` | 否 | `100` | 导航与列表排序权重，越小越靠前 |
| `platforms` | `string[]` | 否 | `["windows","macos","linux"]` | 支持的操作系统列表：`windows`、`macos`、`linux` 或 `*`。宿主自动拦截不兼容当前系统的插件 |
| `persistent` | `boolean` | 否 | `false` | 设为 `true` 时启用**常驻子进程池**（推荐所有 Rust / Go / Zig 插件开启） |
| `autoStart` | `boolean` | 否 | `false` | 设为 `true` 且同时开启 `persistent: true` 并声明 `background:daemon` 权限时，主程序启动即在后台自动拉起该插件进程 |
| `ui` | `object` | 否 | `null` | `{ "entry": "ui/index.html", "mode": "sandbox_iframe" }` |
| `entryCommand` | `string[]` | 否 | `null` | 跨平台统一启动命令数组，如 `["python", "worker.py"]` |
| `entryCommands` | `object` | 否 | `null` | 按系统区分的启动命令映射（优先级高于 `entryCommand`），键为 `windows` / `macos` / `linux` / `*` |
| `permissions` | `string[]` | 否 | `[]` | 最小权限声明列表 |
| `tags` | `string[]` | 否 | `[]` | 搜索与分类标签数组 |
| `openSource` | `boolean` | 否 | 自动推断 | 是否开源；闭源预编译包建议显式填 `false` |
| `distribution` | `string` | 否 | 自动推断 | `"precompiled"`（预编译二进制）/ `"source"`（源码包）/ `"ui_only"`（纯前端） |
| `repoUrl` | `string` | 否 | `null` | **开源代码仓库地址**（GitHub / Gitee 等），插件卡片与市场卡片会直接渲染「源码」跳转按钮 |
| `homepage` | `string` | 否 | `null` | 插件文档或官网主页地址（未配 `repoUrl` 时卡片显示「主页」按钮） |
| `actions` | `array` | 否 | `[]` | 后端暴露的 RPC 动作列表：`{ id, name, description, inputPlaceholder }` |
| `settingsSchema` | `array` | 否 | `[]` | 插件配置页表单声明，详见第 5 节 |

## 4. 纯宿主权限网关（无业务耦合）

宿主只提供通用的操作系统与微内核能力，不耦合任何具体工具业务。插件需在 `permissions` 中声明所需权限：

| 权限标识 | 含义 | 允许调用的宿主能力 |
| :--- | :--- | :--- |
| `storage:local` | 插件隔离 KV 持久化存储 | `DevToolsHost.storage.get / set / delete / list` |
| `fs:read` | 读取本机文本文件、检查路径与列举目录 | `DevToolsHost.fs.readText / listDir / exists` |
| `fs:write` | 写入本机文本文件（自动创建父目录） | `DevToolsHost.fs.writeText` |
| `system:info` | 读取宿主 OS、架构与插件根目录 | `DevToolsHost.call("system.info")` |
| `process:exec` | 执行本机命令行子进程 | `DevToolsHost.exec(program, args, cwd)` |
| `shell:open` | 在系统文件管理器中打开目录 | `DevToolsHost.call("shell.openDir", { path })` |
| `nav:open` | 跳转到其他 UI 插件并传参 | `DevToolsHost.openPlugin()` / `DevToolsHost.plugins.open()` |
| `plugins:discover` | 发现已安装插件及其指令列表 | `DevToolsHost.plugins.list()` |
| `plugins:call` | 跨插件调用其他插件的后端指令（含发现权限） | `DevToolsHost.plugins.invoke()` + `plugins.list()` |
| `events:bus` | 跨插件事件总线广播与订阅 | `DevToolsHost.events.emit()` + `DevToolsHost.onEvent()` |
| `ui:theme` | 安全修改主界面与所有插件的 CSS 主题变量（不开放宿主 DOM/Token 访问） | `DevToolsHost.ui.applyTheme()` / `resetTheme()` |
| `tray:menu` | 向宿主右下角系统托盘右键菜单注册自定义项并接收点击事件 | `DevToolsHost.tray.setItems()` + `onEvent("tray_menu_click")` |
| `background:daemon` | 配合 `autoStart: true` + `persistent: true` 在宿主启动时自动后台拉起进程 | Manifest 声明即可 |
| `system:autostart` | 查询/设置工具箱开机自动启动 | `DevToolsHost.system.getAutostart()` / `setAutostart()` |
| `notify:send` | 发送操作系统原生桌面通知 | `DevToolsHost.notify(title, body)` |
| `process:admin` | 申请系统管理员提权执行命令（Windows UAC / macOS 密码 / Linux pkexec，可改 HKLM 注册表、hosts、系统环境变量、TUN 网卡） | `DevToolsHost.execElevated(program, args, cwd)` |
| `window:open` | 弹出独立插件窗口或置顶无边框悬浮窗（如流量监控球） | `DevToolsHost.window.open(opts)` / `close(label)` |
| `rpc:stdio` | 声明提供 Stdio JSON-RPC 后端 | `DevToolsHost.invokeBackend()` / 运行台 / 跨插件调用 |

> **免权基础能力**：应用内官方统一消息提示（`DevToolsHost.ui.toast` / `DevToolsHost.toast`）、读取/保存自身配置（`DevToolsHost.settings.*`）、写入剪贴板（`DevToolsHost.copyText()`）、读取自身上下文（`DevToolsHost.getContext()`）无需额外声明权限。

## 5. 插件配置页（`settingsSchema`）

只要在 `plugin.json` 中声明 `settingsSchema`，插件中心会自动渲染交互式配置抽屉，并持久化至 `<AppData>/DevTools/plugin_settings/<plugin_id>.json`。

### 支持的 6 种控件类型

| `type` | 渲染控件 | 可选属性 |
| :--- | :--- | :--- |
| `string` | 单行文本框 | `placeholder` |
| `number` | 数字输入框 | `min`、`max`、`placeholder` |
| `boolean` | 开关（Toggle） | - |
| `select` | 下拉选择框 | `options: [{ "label": "显示名", "value": "值" }]` |
| `textarea` | 多行文本域 | `placeholder` |
| `password` | 密码/密钥框（可切换明文） | `placeholder` |

### 在插件中读取与热更新配置

```js
// 读取全部配置（自动合并 schema 默认值）
const cfg = await window.DevToolsHost.settings.getAll();
const val = await window.DevToolsHost.settings.get("algorithm");
await window.DevToolsHost.settings.set("algorithm", "sha256");

// 监听用户在插件中心保存配置时的热更新推送
window.DevToolsHost.onEvent((eventName, payload) => {
  if (eventName === "settings_changed") {
    console.log("最新配置:", payload);
  }
});
```

后端 RPC 插件每次收到请求时，宿主会自动在 `params.settings` 中附带最新完整配置对象。

## 6. 跨插件联动协议（Inter-Plugin Linkage）

1. **能力发现**：`const list = await window.DevToolsHost.plugins.list();`
2. **跨插件调用后端动作**（需 `plugins:call`）：
   ```js
   const rpc = await window.DevToolsHost.plugins.invoke(
     "devtools.ports",
     "list_ports",
     ""
   );
   if (rpc.ok) {
     const ports = JSON.parse(rpc.output);
   }
   ```
3. **带参跳转至目标 UI 插件**（需 `nav:open`）：
   ```js
   await window.DevToolsHost.openPlugin("devtools.api-debug", { port: 8080 });
   // 接收方通过 DevToolsHost.getContext().launchParams 或 onEvent("launch_params", payload) 获取
   ```
4. **全局事件总线**（需 `events:bus`）：
   ```js
   await window.DevToolsHost.events.emit("custom:done", { ok: true });
   window.DevToolsHost.onEvent((eventName, payload) => {
     if (eventName === "custom:done") console.log(payload);
   });
   ```

## 7. UI 插件 Host SDK 完整参考（`window.DevToolsHost`）

加载 `ui.entry` 时，宿主会自动向 `<head>` 注入主题 CSS 变量与 `window.DevToolsHost`：

- **`DevToolsHost.invokeBackend(actionId, input)`**（关键约定）：
  - 调用当前插件自身后端；`input` 会以字符串形式放入 JSON-RPC 的 `params.input`。
  - **返回值结构固定为**：`{ ok: boolean, output: string, durationMs: number, stderr?: string | null }`。
  - **正确解包方式（务必遵守）**：
    ```js
    const rpc = await window.DevToolsHost.invokeBackend("my_action", JSON.stringify({ key: "val" }));
    if (!rpc || !rpc.ok) throw new Error(rpc?.stderr || rpc?.output || "后端执行失败");
    const data = JSON.parse(rpc.output || "{}");
    ```
- `DevToolsHost.getContext()`：返回 `{ pluginId, name, version, permissions, launchParams, hostApiVersion }`。
- `DevToolsHost.settings.getAll() / get(key) / set(key, value)`：读写插件配置。
- `DevToolsHost.storage.get(key) / set(key, val) / delete(key) / list()`：插件隔离 KV 存储。
- `DevToolsHost.fs.readText(path) / writeText(path, content) / listDir(path) / exists(path)`：通用本地文件读写与目录列举（需 `fs:read` / `fs:write`）。
- `DevToolsHost.plugins.list() / invoke(pluginId, actionId, input) / open(pluginId, params)`：跨插件联动。
- `DevToolsHost.events.emit(eventName, payload)` & `DevToolsHost.onEvent((eventName, payload) => ...)`：跨窗口全局事件总线（需 `events:bus`；Tauri 模式下会通过全局 `plugin-bus-event` 同步广播至主窗口与所有已打开的插件独立窗口）。
- **`DevToolsHost.ui.toast` / `DevToolsHost.toast`**（官方统一消息提示，**免权、强烈推荐**）：
  - 插件应统一调用宿主提供的官方 Toast 组件展示应用内轻提示，避免各插件自行实现样式和位置不一的消息气泡。
  - 支持四种语义类型：`success`、`error`、`warning`、`info`，可选 `title` 与 `durationMs`（1200–10000ms）：
    ```js
    // 语义化快捷调用（推荐）
    DevToolsHost.ui.toast.success("配置已保存并生效");
    DevToolsHost.ui.toast.error("启动服务失败：端口 3306 已被占用", "启动失败");
    DevToolsHost.ui.toast.warning("请先选择下载目录");
    DevToolsHost.ui.toast.info("正在后台刷新本地版本...");

    // 通用调用形式（DevToolsHost.toast 为同义简写）
    DevToolsHost.toast("下载完成", "success", { title: "软件环境", durationMs: 3500 });
    ```
  - 与 `DevToolsHost.notify(title, body)` 的区别：`ui.toast` 用于应用内操作反馈（免权、统一顶部悬浮样式）；`notify` 用于操作系统的桌面级系统通知（需声明 `notify:send`）。
- `DevToolsHost.ui.getTheme() / applyTheme(tokens) / resetTheme()`：主题换肤（需 `ui:theme`）。允许安全修改白名单 CSS 变量：`bg`、`surface`、`surface-soft`、`border`、`border-strong`、`primary`、`primary-hover`、`primary-soft`、`text`、`muted`、`subtle`、`titlebar-bg`、`modal-bg`、`radius`；宿主会自动广播 `theme_changed` 事件到所有插件。
- `DevToolsHost.tray.setItems([{ id, label }])`：动态注册/替换当前插件在系统托盘右键菜单中的子项（需 `tray:menu`；传空数组可清空）；点击菜单项时插件通过 `onEvent("tray_menu_click", { itemId })` 接收。
- `DevToolsHost.system.info() / getAutostart() / setAutostart(enabled)`：读取系统信息（需 `system:info`）或查询/设置工具箱开机自动启动（需 `system:autostart`）。
- `DevToolsHost.notify(title, body)`：发送原生桌面系统通知（需 `notify:send`）。
- `DevToolsHost.exec(program, args, cwd)`：以当前用户权限执行本机命令（需 `process:exec`）。
- `DevToolsHost.execElevated(program, args, cwd)`：申请管理员提权执行命令（需 `process:admin`，Windows 拉起 UAC / macOS `osascript` / Linux `pkexec`）。
- `DevToolsHost.window.open({ label, title, width, height, alwaysOnTop, decorations })` & `DevToolsHost.window.close(label)`：打开/关闭插件独立窗口或置顶悬浮窗（需 `window:open`；不同 `label` 支持同时打开多窗口，禁止关闭主窗口 `"main"`）。
- `DevToolsHost.call(method, params)`：底层网关调用（如 `system.info`、`shell.openDir`）。
- `DevToolsHost.copyText(text)`：写入剪贴板。

### 静态资源自动内联与视觉主题变量

- **多文件自由拆分**：`ui/index.html` 中相对路径引用的本地 `<link rel="stylesheet" href="./style.css">`、`<script src="./app.js"></script>` 以及 `<img src="./logo.png">`（支持 `png/jpg/jpeg/gif/webp/svg/ico`）都会由宿主自动安全内联，无需构建打包器即可直接开发。
- **自动注入的 CSS Tokens**：`--dt-bg (#F2F6FC)`、`--dt-surface (#FFFFFF)`、`--dt-surface-soft (#F8FAFC)`、`--dt-border (#E5ECF6)`、`--dt-primary (#1A73F8)`、`--dt-primary-hover (#1565D8)`、`--dt-primary-soft (#EBF3FF)`、`--dt-text (#1E293B)`、`--dt-muted (#64748B)`、`--dt-subtle (#94A3B8)`、`--dt-green (#059669)`、`--dt-green-soft (#ECFDF5)`、`--dt-red (#DC2626)`、`--dt-red-soft (#FEF2F2)`、`--dt-amber (#D97706)`。

## 8. 支持的后端语言、跨平台启动命令与模板（Stdio JSON-RPC 2.0）

宿主对后端语言**零限制**：只要进程能从 UTF-8 `stdin` 逐行读取 JSON 并向 `stdout` 逐行输出 JSON（NDJSON），即可作为插件后端。

### 8.1 支持的语言与 `entryCommands` 速查表

| 语言 / 运行时 | 推荐模式 | `entryCommands` 写法示例 | 注意事项 |
| :--- | :--- | :--- | :--- |
| **Rust** | 常驻 (`persistent: true`) | `windows`: `["target/release/my.exe"]`、`macos`/`linux`: `["target/release/my"]` | 存在 `Cargo.toml` 时宿主自动构建与热重编 |
| **Go** | 常驻 (`persistent: true`) | `windows`: `["bin/my.exe"]`、`macos`/`linux`: `["bin/my"]` | 建议预编译打包为 `.dtplugin`，零依赖 |
| **C / C++ / Zig** | 常驻 (`persistent: true`) | `windows`: `["bin/my.exe"]`、`macos`/`linux`: `["bin/my"]` | 记得每次输出后 `fflush(stdout)` |
| **Python** | 常驻或单次 | `windows`: `["python", "-u", "main.py"]`、`macos`/`linux`: `["python3", "-u", "main.py"]` | 加 `-u` 或 `flush=True` 禁用输出缓冲 |
| **Node.js** | 常驻或单次 | `*`: `["node", "index.js"]` | 用 `readline` 逐行读 `stdin` 支持常驻 |
| **Shell / PowerShell** | 单次 (`persistent: false`) | `windows`: `["powershell", "-NoProfile", "-File", "run.ps1"]`、`linux`/`macos`: `["bash", "run.sh"]` | 适合轻量本机自动化脚本 |

### 请求格式（宿主写入插件 `stdin`）

```json
{"jsonrpc":"2.0","id":1,"method":"my_action","params":{"input":"{\"foo\":\"bar\"}","settings":{"algorithm":"fnv64"}}}
```

### 响应格式（插件写入 `stdout`，必须单行 JSON + 换行）

- **成功**：`{"jsonrpc":"2.0","id":1,"result":{"foo":"bar"}}`（宿主会将 `result` 序列化进 `PluginInvokeResult.output`；若 `result` 为 `{"output":"纯文本"}` 则直接取 `output` 字符串）
- **错误**：`{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"错误说明"}}`

### Rust 原生常驻插件最小模板（`src/main.rs`）

```rust
use std::io::{self, BufRead, BufWriter, Write};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        // 解析请求后向 stdout 输出单行 JSON-RPC 2.0 响应；调试日志一律打印到 eprintln! (stderr)
        let resp = r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true,"msg":"hello from rust"}}"#;
        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
```

### Python 常驻插件最小模板（`main.py`）

```python
import json, sys

for line in sys.stdin:
    raw = line.strip()
    if not raw:
        continue
    req = json.loads(raw)
    req_id = req.get("id", 1)
    method = req.get("method", "")
    user_input = (req.get("params") or {}).get("input", "")
    resp = {"jsonrpc": "2.0", "id": req_id, "result": {"output": f"{method}: {user_input}"}}
    print(json.dumps(resp, ensure_ascii=False), flush=True)
```

### Node.js 常驻插件最小模板（`index.js`）

```js
const readline = require("readline");
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });

rl.on("line", (line) => {
  const raw = line.trim();
  if (!raw) return;
  const req = JSON.parse(raw);
  const input = (req.params && req.params.input) || "";
  process.stdout.write(
    JSON.stringify({ jsonrpc: "2.0", id: req.id ?? 1, result: { output: `${req.method}: ${input}` } }) + "\n"
  );
});
```

### Go 常驻插件最小模板（`main.go`）

```go
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
)

func main() {
	scanner := bufio.NewScanner(os.Stdin)
	writer := bufio.NewWriter(os.Stdout)
	for scanner.Scan() {
		var req map[string]any
		if err := json.Unmarshal(scanner.Bytes(), &req); err != nil {
			continue
		}
		resp := map[string]any{"jsonrpc": "2.0", "id": req["id"], "result": map[string]any{"ok": true}}
		b, _ := json.Marshal(resp)
		fmt.Fprintln(writer, string(b))
		writer.Flush()
	}
}
```

### 自动编译与进程生命周期
- **Rust 自动构建与热重编**：只要插件目录存在 `Cargo.toml` 且入口指向 `target/release/...`，宿主在**首次调用**或检测到 `Cargo.toml` / `Cargo.lock` / `src/` 目录下任意源文件更新晚于已编译二进制时，会**自动停止旧常驻进程并执行 `cargo build --release`**。
- **零黑窗与崩溃自愈**：Windows 下自动附加 `CREATE_NO_WINDOW`；常驻进程异常退出时宿主会自动拉起重建。
- **严禁污染 `stdout`**：所有调试日志必须输出到 `stderr`。

## 9. 开发、调试与给 AI Agent 使用的标准流程

1. 点击插件中心顶部 **「插件目录」**，在 `<AppData>/DevTools/plugins/` 下新建插件文件夹。
2. 需要 AI Agent 帮你写新插件时，在插件中心「开发文档」弹窗点击 **「复制路径喂给 Agent」**，把本文件直接交给 Agent 即可。
3. 编写完 `plugin.json`、`ui/index.html`（及可选 Rust/Python/Node 后端）后，回到插件中心点击 **「热重载」** 立即生效；修改 Rust 源码后直接调用即可自动重编。

## 10. 闭源预编译插件（`.dtplugin`）打包与独立市场发布

宿主同时支持 **开源源码插件** 与 **闭源预编译插件**，无需暴露源码，也不要求用户本机安装 Rust/Node/Python 编译器：

1. **闭源插件目录结构**（解压后与 `.dtplugin` 内部一致）：
   - `plugin.json`：声明 `"openSource": false`、`"distribution": "precompiled"`，并将 `entryCommands` 指向 `bin/<可执行文件>`。
   - `ui/`（可选）：构建/混淆后的前端静态资源。
   - `bin/`：预编译好的原生可执行文件（Rust/Go/C++ 等任意语言均可；macOS/Linux 解压和启动时宿主会自动赋予 `0o755` 执行权限）。
2. **宿主一键打包闭源包**：在「插件中心 → 已安装」卡片底部点击 **打包图标（Package）**，宿主会自动编译 Release、剥离 `src/` 与 `Cargo.toml`、自动改写 `plugin.json` 并输出 `.dtplugin` 文件至 `<AppData>/DevTools/packages/`。
3. **对接独立 GitHub 插件仓库**：将打包好的 `.dtplugin` 上传至 GitHub Releases，并在独立插件仓库根目录的 `registry.json` 中登记元数据与分平台 `downloads` 链接；详细规范见同目录下的 `PLUGIN_MARKET_SPEC.md`。
