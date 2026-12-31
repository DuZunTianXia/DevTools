# DevTools 插件市场与自建仓库规范

本文档定义了 **插件市场仓库 / 自建私有市场** 的标准目录结构、`registry.json` 市场索引格式，以及 **开源插件** 与 **闭源预编译 `.dtplugin` 分发包** 的打包发布规范。

---

## 1. 插件仓库推荐目录结构

在 GitHub、Gitee 或任意静态文件服务器 / 对象存储上维护一个市场索引仓库，根目录存放 `registry.json` 即可接入工具箱：

```text
my-plugins-market/
├── registry.json                    # 市场核心索引（宿主直接拉取此文件）
├── README.md
├── .github/                         # 可选：自动编译与发布工作流
│   └── workflows/
│       └── release-plugins.yml
└── plugins/                         # 可选：开源插件源码目录（闭源插件无需放源码）
    └── my-awesome-plugin/
        ├── plugin.json
        └── ui/index.html
```

- **开源插件**：可将源码放在 `plugins/<plugin-folder>/`，也可同时上传预编译 `.dtplugin` 包实现零编译安装。
- **闭源插件**：只需在 `registry.json` 中登记元数据，并将编译好的 `.dtplugin` 包托管在 Releases、对象存储或任意直链地址。

---

## 2. 市场索引文件 `registry.json` 规范

宿主在「插件市场 → 市场源管理」中支持添加任意数量的 `registry.json`（既可以是 GitHub Raw 远程地址，也可以是本机绝对路径用于离线调试）。

```json
{
  "schemaVersion": 1,
  "name": "DevTools 官方插件市场",
  "description": "DevTools 官方与社区插件索引",
  "plugins": [
    {
      "id": "devtools.env-manager",
      "name": "软件环境管理",
      "version": "1.1.0",
      "description": "本机开发语言、本地服务与 PATH 诊断工具（支持预编译零编译直接运行）。",
      "author": "DevTools Official",
      "category": "核心工具",
      "icon": "layers",
      "kind": "hybrid",
      "platforms": ["windows", "macos", "linux"],
      "tags": ["env", "rust", "system"],
      "openSource": true,
      "distribution": "precompiled",
      "repoUrl": "https://github.com/yourname/devtools-env-manager",
      "homepage": "<你的插件主页或文档地址>",
      "changelog": "新增服务快速探活与配置热同步",
      "downloads": {
        "windows": "<Release直链>/devtools-env-manager-v1.1.0-windows-x86_64.dtplugin",
        "macos": "<Release直链>/devtools-env-manager-v1.1.0-macos-aarch64.dtplugin",
        "linux": "<Release直链>/devtools-env-manager-v1.1.0-linux-x86_64.dtplugin"
      }
    },
    {
      "id": "vendor.pro-db-studio",
      "name": "商业版数据库增强引擎",
      "version": "2.0.3",
      "description": "闭源预编译商业插件示例：仅分发编译产物与前端界面，不含源码，用户端无需安装 Rust/Node 编译器。",
      "author": "Acme Studio",
      "category": "数据库",
      "icon": "database",
      "kind": "hybrid",
      "platforms": ["windows", "macos"],
      "tags": ["database", "closed-source", "pro"],
      "openSource": false,
      "distribution": "precompiled",
      "changelog": "优化大表导出速度并修复连接池超时",
      "downloads": {
        "windows": "<Release或CDN直链>/vendor-pro-db-studio-v2.0.3-windows-x86_64.dtplugin",
        "macos": "<Release或CDN直链>/vendor-pro-db-studio-v2.0.3-macos-aarch64.dtplugin"
      }
    },
    {
      "id": "community.json-formatter",
      "name": "纯前端 JSON 格式化",
      "version": "1.0.0",
      "description": "纯前端 UI 插件，跨平台通用，只需一个包。",
      "author": "Community",
      "category": "开发辅助",
      "icon": "code",
      "kind": "ui_tool",
      "platforms": ["*"],
      "tags": ["json", "ui"],
      "openSource": true,
      "distribution": "ui_only",
      "downloads": {
        "*": "./dist/community-json-formatter-v1.0.0-universal.dtplugin"
      }
    }
  ]
}
```

### 字段说明

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `id` | 是 | 全局唯一插件 ID，必须与压缩包内 `plugin.json` 的 `id` 一致 |
| `version` | 是 | 语义化版本号（如 `1.2.0`），宿主据此与本地已装版本对比并自动提示「可更新」 |
| `openSource` | 否 | `true` 表示开源插件（默认）；`false` 表示闭源插件，市场卡片会显示「闭源预编译」标识 |
| `repoUrl` | 否 | 开源代码仓库地址（GitHub / Gitee 等）；配置后市场卡片与审核队列会直接显示「源码」直达链接 |
| `homepage` | 否 | 插件文档或官网主页地址 |
| `distribution` | 否 | `precompiled`（预编译二进制）/ `source`（源码包）/ `ui_only`（纯前端） |
| `platforms` | 否 | 支持的系统列表：`["windows", "macos", "linux"]` 或 `["*"]` |
| `downloads` | 是 | 按操作系统映射的 `.dtplugin` 或 `.zip` 包路径；支持远程直链、本地绝对路径或相对于 `registry.json` 的相对路径（如 `./dist/xxx.dtplugin`） |
| `checksums` | 否 | 按操作系统映射的 `SHA-256` 摘要（键与 `downloads` 一致，如 `{"windows":"..."}` 或 `{"*":"..."}`）；支持带或不带 `sha256:` 前缀，宿主安装时自动校验 |
| `sha256` | 否 | 单一全局 `SHA-256` 摘要兜底字段（当 `checksums` 未提供当前系统键时生效） |
| `changelog` | 否 | 当前版本更新日志，将展示在市场卡片上 |

---

## 2.1 内置官方市场源与发布器（GitHub / Gitee 双端）

- **内置默认市场源**：主程序首次启动（本地尚无 `market_sources.json`）时自动内置两个官方源，默认仅启用 **Gitee 国内镜像** 加速下载，GitHub 作为备用；用户可随时切换或删除（删除后写入 `market_sources.json`，重启不会自动恢复）。
  - Gitee（默认启用）：`https://gitee.com/XiaoLangGittee/DevTools-Plugins/raw/main/registry.json`
  - GitHub（默认关闭）：`https://raw.githubusercontent.com/DuZunTianXia/DevTools-Plugins/main/registry.json`
- **官方源防抢占**：市场合并时，第三方源无法通过伪造更高版本号抢占 `gitee-official` / `github-official` 中的同 `id` 插件。
- **一键双端发布器**：在「插件中心 → 发布配置」中配置 GitHub（需 `repo` 权限 Token）与 Gitee（需 `projects` 权限私人令牌）目标后，点击任意插件卡片的 **🚀 发布图标** 即可自动打包 `.dtplugin`、计算 `SHA-256`、创建/复用 Release 上传附件并增量合并更新 `registry.json`（Token 仅存本机 `<AppData>/DevTools/publisher_config.json`）。
- **Gitee 注意事项**：新建 Gitee 仓库默认强制为私有（需在网页或通过 `PATCH` 设为公开后，`/raw/` 直链才可免令牌访问）；调用 `attach_files` 上传附件时需在 query 参数携带 `access_token`。
- **社区申请与多源审核流**：开发者可在插件卡片点击「申请发布」（支持免 Token 自动跳转预填 Issue 页面，或填写个人普通 Token 直交 API）。**仅当本机配置的 Token 经接口校验拥有仓库 `push` / `maintain` / `admin` 权限时**，顶栏才会显示「审核队列」按钮；管理员审核通过时可自由勾选单个或多个目标市场源合并发布，并自动关闭原申请 Issue。

---

## 3. 闭源预编译插件包（`.dtplugin`）结构规范

`.dtplugin` 本质上是标准 ZIP 压缩包（宿主同时兼容 `.dtplugin` 与 `.zip` 后缀，兼容根级 `plugin.json` 或单层目录包裹的压缩包）。

闭源插件打包时 **不包含** `src/`、`Cargo.toml`、`Cargo.lock`、`target/`，仅包含运行所需产物：

```text
my-closed-plugin-v1.0.0-windows-x86_64.dtplugin (ZIP)
├── plugin.json              # openSource: false, distribution: "precompiled"
├── ui/                      # 可选：构建/混淆后的前端静态资源 (HTML/JS/CSS/图片)
│   └── index.html
└── bin/                     # 预编译好的原生可执行文件（Rust / Go / C++ 等任意语言）
    └── my-closed-plugin.exe
```

对应的 `plugin.json` 关键配置：

```json
{
  "manifestVersion": 2,
  "id": "vendor.my-closed-plugin",
  "name": "我的闭源原生插件",
  "version": "1.0.0",
  "kind": "hybrid",
  "openSource": false,
  "distribution": "precompiled",
  "persistent": true,
  "platforms": ["windows"],
  "ui": { "entry": "ui/index.html" },
  "entryCommands": {
    "windows": ["bin/my-closed-plugin.exe"]
  }
}
```

### 一键闭源打包（宿主内置打包器）

在工具箱「插件中心 → 已安装」列表中，点击任意插件卡片底部的 **打包图标（`Package`）**，宿主会自动完成：
1. 若为 Rust 源码插件且尚未编译 Release，自动执行 `cargo build --release`。
2. 仅提取 `ui/`、`assets/`、`resources/` 与编译好的二进制文件至 `bin/` 目录，彻底剥离 `src/` 与 `Cargo.toml`。
3. 自动改写 `plugin.json`（设置 `"openSource": false`、`"distribution": "precompiled"` 并将 `entryCommands` 指向 `bin/<exe>`）。
4. 输出 `.dtplugin` 文件到应用数据目录的 `packages/` 文件夹，可直接上传至 GitHub Releases 或发给用户通过「导入插件包」一键安装！

---

## 4. 版本更新、原子替换与数据保留机制

当用户在插件市场点击「一键更新」或通过「导入插件包」安装同 `id` 的新版本时：
1. 若市场索引提供了 `checksums` / `sha256`，宿主先执行 `SHA-256` 完整性校验，不匹配立即中止安装。
2. 宿主会先安全停止该插件正在运行的常驻进程（释放 Windows `.exe` 文件锁）。
3. 在 `.staging-<id>-<ts>` 临时目录解压并校验 `plugin.json` 及路径安全性（防止路径穿越）。
4. **防目录名撞车**：若清洗后的目标目录已存在且其中 `plugin.json` 的 `id` 与当前包不同（例如 `com.foo.bar` vs `com-foo-bar`），自动追加 `id` 的 `SHA-256` 前 8 位后缀，绝不误删其他插件。
5. **三阶段回滚式原子替换**：`target → .backup`，`staging → target`（若失败自动清理并把 `.backup` 回滚回 `target`），确认成功后才删除 `.backup`，并在 macOS/Linux 上自动为 `bin/*` 赋予 `0o755` 可执行权限。
6. 用户的插件配置（`plugin_settings/<id>.json`）与 KV 存储数据（`plugin_storage/<id>.json`）存放在独立目录且采用临时文件原子写入，**更新后 100% 完整保留**。
