# 工具箱 (DevTools)

基于 **Rust + Tauri v2** 构建的**纯插件微内核**本地开发工具箱。主程序仅作为轻量级微内核宿主，所有业务工具均以独立 Manifest v2 插件的形式运行、安装与扩展。

## 核心特性

- **多语言常驻插件微内核**：后端支持 Rust / Go / Python / Node.js / C++ / Zig / Shell 等任意语言，Stdio JSON-RPC 2.0 通信，Rust 插件自动构建与递归 `src/` 热重编。
- **GitHub & Gitee 双端插件市场**：内置 Gitee（默认启用加速）与 GitHub 官方源，支持自定义/自建 `registry.json` 市场源、三平台精确发布（Windows / macOS / Linux）、`SHA-256` 校验与三阶段回滚式原子替换。
- **社区申请与权限门控审核流**：任意开发者可在软件内免 Token 发起发布申请（自动打包并预填 Issue）；仅当管理员 Token 经接口验证拥有仓库 `push`/`maintain`/`admin` 权限时才显示「审核队列」，支持下载校验、试装与单选/多选市场源合并发布。
- **安全系统级扩展能力**：支持真系统托盘与插件托盘菜单（`tray:menu`）、`autoStart` 后台守护（`background:daemon`）、开机自启（`system:autostart`）、原生桌面通知（`notify:send`）、管理员提权执行（`process:admin`）、多窗口/置顶悬浮窗（`window:open`）、跨窗口全局事件总线（`events:bus`）以及受控主题换肤（`ui:theme`）。
- **拖拽排序与检查更新**：顶栏插件支持横向滚动与直接拖拽排序（持久化保存）；「关于」页支持真实检查 Gitee / GitHub Latest Release 更新。

## 目录结构

```text
DevTools/
├── crates/
│   ├── core/            # 共享领域模型与错误定义（无 UI 依赖）
│   ├── platform/        # 插件宿主、常驻进程池、市场、双端发布器、审核流与系统能力
│   └── app-service/     # 统一应用服务层与权限网关（Facade，无 UI 依赖）
├── apps/
│   └── tauri-app/       # Tauri v2 桌面壳层 + React/TypeScript/Tailwind CSS 前端界面
├── plugins/             # 官方内置 Manifest v2 插件（同步至 <AppData>/DevTools/plugins/）
└── docs/
    ├── PLAN.md                      # 演进规划与架构文档
    ├── PLUGIN_DEVELOPMENT_GUIDE.md  # Manifest v2 插件开发完整手册
    └── PLUGIN_MARKET_SPEC.md        # 自建插件市场与 .dtplugin 分发包规范
```

## 快速启动

```bash
cd apps/tauri-app
pnpm install

# 仅在浏览器中预览界面
pnpm dev

# 启动完整的 Rust + Tauri v2 桌面应用
pnpm tauri dev
```

## 测试与校验

```bash
# 运行 Rust 核心层、宿主、市场、发布器与审核流单元测试
cargo test -p devtools-core -p devtools-platform -p devtools-app-service

# 前端类型检查与构建
cd apps/tauri-app && pnpm build
```

## 规范文档

- 插件开发规范：[PLUGIN_DEVELOPMENT_GUIDE.md](docs/PLUGIN_DEVELOPMENT_GUIDE.md)
- 插件市场与自建仓库规范：[PLUGIN_MARKET_SPEC.md](docs/PLUGIN_MARKET_SPEC.md)
- 官方插件市场：[Gitee](https://gitee.com/XiaoLangGittee/DevTools-Plugins) · [GitHub](https://github.com/DuZunTianXia/DevTools-Plugins)

## License

[MIT](LICENSE)
