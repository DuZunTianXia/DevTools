# 软件环境管理插件 (`devtools.env-manager`)

独立完整的混合型（Hybrid）内置插件，包含独立前端界面与独立 Rust 常驻后端进程。

## 目录结构

- `plugin.json`: 插件清单（声明 `hybrid` 类型、跨平台支持、独立 Rust 后端命令、UI 入口、权限及 `settingsSchema` 配置项）
- `ui/index.html`: 独立沙箱前端界面（语言运行时管理、服务启停与配置/日志编辑、Rust 后端扫描与 PATH 诊断、跨插件联动）
- `Cargo.toml` / `src/main.rs`: 零依赖 Rust 常驻 JSON-RPC 2.0 后端进程（首次调用自动编译 `cargo build --release`）

## 后端动作

- `scan_runtimes`: 实时扫描系统 PATH 中常见的语言运行时、数据库客户端与开发工具路径及版本
- `check_path_entries`: 检查系统 PATH 中的目录是否存在及是否存在重复路径
