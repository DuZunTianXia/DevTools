# 工具箱 (DevTools)

基于 **Rust + Tauri v2** 构建的**纯插件微内核**本地开发工具箱。主程序仅作为轻量级微内核宿主（权限网关、沙箱 UI 容器、常驻 JSON-RPC 2.0 进程池、插件市场与打包器），所有业务工具均以独立 Manifest v2 插件的形式运行与扩展。

## 目录结构

```text
DevTools/
├── crates/
│   ├── core/            # 共享领域模型与错误定义（无 UI 依赖）
│   ├── platform/        # 插件宿主、常驻进程池、市场索引、.dtplugin 打包与 SHA-256 校验
│   └── app-service/     # 统一应用服务层与权限网关（Facade，无 UI 依赖）
├── apps/
│   └── tauri-app/       # Tauri v2 桌面壳层 + React/TypeScript/Tailwind CSS 前端界面
├── plugins/             # 官方内置 Manifest v2 插件（同步至 <AppData>/DevTools/plugins/）
│   ├── devtools-env-manager/
│   ├── devtools-ports/
│   ├── devtools-api-debug/
│   └── devtools-db-assistant/
└── docs/
    ├── PLAN.md                      # 演进规划与架构文档
    ├── PLUGIN_DEVELOPMENT_GUIDE.md  # Manifest v2 插件开发完整手册
    └── PLUGIN_MARKET_SPEC.md        # 独立插件市场与 .dtplugin 分发包规范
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
# 运行 Rust 核心层、宿主与市场单元测试
cargo test -p devtools-core -p devtools-platform -p devtools-app-service

# 前端类型检查与构建
cd apps/tauri-app && pnpm build
```

## 插件开发与分发

- 开发新插件请查阅 [PLUGIN_DEVELOPMENT_GUIDE.md](docs/PLUGIN_DEVELOPMENT_GUIDE.md)（支持 `hybrid` / `ui_tool` / `rpc_tool`，后端支持 Rust / Go / Python / Node.js 等任意语言）。
- 对接独立插件仓库与 `.dtplugin` 闭源预编译分发包请查阅 [PLUGIN_MARKET_SPEC.md](docs/PLUGIN_MARKET_SPEC.md)。
- 市场索引 `registry.json` 支持可选的 `sha256` / `checksums` 字段，宿主在安装时会自动执行 SHA-256 校验；打包闭源 `.dtplugin` 时会自动输出对应的 SHA-256 摘要。

## License

[MIT](LICENSE)
