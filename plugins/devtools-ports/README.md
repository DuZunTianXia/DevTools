# 端口检测与进程管理插件 (`devtools.ports`)

本目录是一个**完整自包含的混合架构插件（Hybrid Rust + UI）**：

- `plugin.json`：Manifest v2 清单，声明三端 `entryCommands`、`persistent: true` 常驻进程池、`actions`、权限及 `settingsSchema`。
- `Cargo.toml` + `src/main.rs`：零外部依赖的独立 Rust 常驻 JSON-RPC 2.0 后端，暴露 `list_ports` 和 `kill_port` 指令，可供插件中心运行台或其他插件通过 `DevToolsHost.plugins.invoke("devtools.ports", "list_ports", "")` 直接联动调用。
- `ui/index.html`：独立前端沙箱界面。
