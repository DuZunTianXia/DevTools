# 本地开发工具箱项目规划与架构设计文档

> **架构演进说明**：本项目早期规划为单体多模块工具箱（且原计划不做插件市场）。现已演进为 **Manifest v2 纯插件微内核宿主 + 独立插件市场** 架构：主程序仅保留 `crates/core`、`crates/platform`、`crates/app-service` 与薄 UI 壳层 `apps/tauri-app`，原环境管理、端口检测、API 调试、数据库助手均已拆分为 `plugins/` 下的独立插件。最新插件与市场规范请以 [PLUGIN_DEVELOPMENT_GUIDE.md](PLUGIN_DEVELOPMENT_GUIDE.md) 和 [PLUGIN_MARKET_SPEC.md](PLUGIN_MARKET_SPEC.md) 为准。

## 1. 项目定位与范围界定

### 1.1 项目目标
构建一款**原生、轻量、高性能**的本地开发环境管理与开发者日常工具箱。前期采用 **Rust + Tauri v2** 快速交付可用版本，同时在架构层面将核心业务与 UI 渲染层彻底解耦，确保后续可低成本平滑迁移至 **Rust + 纯 GPU 渲染架构**（如 GPUI、iced 或自研 wgpu 渲染器）。

### 1.2 与 FlyEnv 的差异化定位
参考 [FlyEnv](https://github.com/xpf0000/FlyEnv) 的原生本地运行理念（不强依赖 Docker 即可管理多版本运行时与基础服务），但在功能边界上做明确收敛，避免大而全带来的维护负担：

| 维度 | FlyEnv | 本项目（DevTools） |
| :--- | :--- | :--- |
| **环境管理范围** | 覆盖语言、数据库、Web 服务器（Nginx/Apache）、本地站点与 HTTPS、内网穿透、容器、AI/MCP 等 | **严格收敛**：仅涵盖**编程语言**、**数据库服务器**、**缓存与消息队列**三类 |
| **不纳入范围** | — | 不做 Nginx/Apache 虚拟主机、本地域名/HTTPS 证书、图片处理、内网穿透、插件市场与 AI Agent 集成 |
| **开发者工具** | 偏向环境运维辅助 | 内置高频开发工具：**端口检测**、**API 调试**、**数据库助手**，且与本地托管服务联动 |
| **技术演进路线** | Electron / Web 技术栈 | **Rust Core + Tauri v2** 起步，预留无痛迁移至 **Rust + 纯 GPU UI** 的架构接口 |

---

## 2. 总体架构设计（面向纯 GPU 迁移的解耦方案）

为了保证后续从 Tauri 迁移到纯 GPU UI 时**无需重写任何业务逻辑**，项目采用 **Cargo Workspace + 六边形/分层架构**，核心原则是：**UI 壳层极薄，所有状态与业务完全沉淀在纯 Rust Core 中**。

### 2.1 Cargo Workspace 目录规划

```text
DevTools/
├── docs/                        # 项目规划与设计文档
├── manifests/                   # 远程/本地软件版本清单规范（JSON/TOML）
├── crates/
│   ├── core/                    # 领域模型、错误定义、配置管理、事件总线、日志基础
│   ├── platform/                # 平台抽象层（Windows/macOS/Linux 差异收敛）
│   ├── env-manager/             # 语言版本下载/校验/安装、Shim、环境变量管理
│   ├── service-manager/         # 数据库/缓存/MQ 进程生命周期、配置模板、健康检查
│   ├── toolbox/                 # 端口检测、API 调试引擎、数据库助手连接与查询引擎
│   └── app-service/             # 统一应用服务层（Facade），暴露纯 Rust 异步 API 与事件流
└── apps/
    ├── tauri-app/               # 第一阶段前端壳层（Tauri v2 胶水层 + Web 前端）
    └── gpu-app/                 # 第二阶段预留（纯 Rust GPU UI，直接依赖 app-service）
```

### 2.2 迁移友好的四条架构铁律

1. **核心层零 UI 框架依赖**：`crates/*` 中任何 crate 严禁引入 `tauri`、`gpui`、`iced` 等 UI 相关依赖。所有交互通过 `crates/app-service` 暴露的异步方法（Command/Query）与订阅通道（`tokio::sync::broadcast` / `watch`）完成。
2. **领域状态单一真相源（Single Source of Truth）**：下载进度、安装状态、服务运行态（Stopped/Starting/Running/Error）、端口列表、API 请求历史等均由 Rust 侧维护。前端仅持有瞬时视图状态（输入草稿、滚动条位置、选中项）。
3. **强类型契约与双模传输**：
   - `app-service` 的所有请求参数、返回值、推送事件均使用纯 Rust 结构体并派生 `Serialize, Deserialize, Clone, Debug`。
   - **Tauri 阶段**：`apps/tauri-app` 仅做 1:1 的 `#[tauri::command]` 转发，配合 `tauri-specta` 自动生成前端 TypeScript 类型，事件通过 `tauri::Emitter` 转发。
   - **纯 GPU 阶段**：`apps/gpu-app` 直接在进程内调用 `app-service` 的 Rust 方法，零 IPC 序列化开销。
4. **平台抽象层（PAL）隔离**：将操作系统强相关的操作全部收敛到 `crates/platform`，对外暴露统一 trait：
   - 环境变量读写与系统广播（如 Windows 注册表 `HKCU\Environment` + `WM_SETTINGCHANGE`，Unix Shell Profile）。
   - 进程树管理与防孤儿进程（如 Windows Job Object，Unix Process Group）。
   - 系统端口与进程映射查询（Windows IP Helper API，macOS/Linux `lsof`/`ss`）。
   - 符号链接 / Windows Junction 创建。

---

## 3. 核心功能模块规划

### 3.1 版本与环境管理（Environment & Runtime Manager）

#### A. 编程语言管理
- **首批支持范围**：Node.js、Python、Go、Java（JDK）、Rust（后续可按需扩展 PHP / .NET，但保持克制）。
- **核心能力**：
  - **版本清单与镜像源**：通过独立的版本清单（Manifest）拉取各语言可用版本列表，支持官方源与国内镜像源切换。
  - **预编译包安装**：直接下载官方或可信社区预编译压缩包，执行 SHA256 校验与解压，不从源码编译；支持下载进度条、取消与断点续传。
  - **多版本并存与切换**：
    - **全局切换**：维护统一的 `bin/current` 入口（通过符号链接或 Windows Junction 指向当前激活版本），系统 `PATH` 只需添加一次，避免频繁污染 `PATH`。
    - **项目级版本隔离**（二期）：在项目根目录生成配置文件（如 `.devtools.toml`），配合轻量级 **Rust Shim 可执行文件**或 Shell Hook，进入目录时自动解析并使用该项目指定的语言版本。
  - **已安装版本管理**：查看占用空间、一键卸载、打开安装目录、检测本机已存在的外部版本（可选纳管）。

#### B. 数据库服务器管理
- **首批支持范围**：MySQL（或 MariaDB）、PostgreSQL。
- **核心能力**：
  - **多版本安装与数据解耦**：二进制程序目录与数据目录（`data/`）分离，支持同一数据库多版本并存、独立配置端口与数据路径。
  - **一键初始化**：自动执行首次初始化流程（如 `mysqld --initialize-insecure` / `initdb`），生成默认配置文件与初始账号信息。
  - **服务生命周期控制**：启动、停止、重启、状态探活（TCP/协议级健康检查）、进程资源监控（CPU/内存）。
  - **配置与日志**：可视化修改核心常用配置项（端口、监听地址、字符集、最大连接数等）并支持直接编辑原始配置文件；实时流式查看服务运行日志与错误日志。

#### C. 缓存与消息队列管理
- **首批支持范围**：
  - **缓存**：Redis（或兼容分支 Valkey，Windows 下可选原生编译版或 Memurai/Redis-Windows 预编译包）。
  - **消息队列**：优先支持轻量、跨平台友好、单二进制或易部署的组件，如 **NATS**、**RabbitMQ**（或按需增加 Kafka/Redpanda）。
- **核心能力**：复用 `service-manager` 统一抽象，具备多版本管理、端口/密码配置、启停控制、状态监控与实时日志流。
- **服务组（Startup Groups）**（二期）：支持将常用组合（如 `PostgreSQL 16 + Redis 7`）保存为一个启动组，一键全部启动或停止。

#### D. 环境变量快捷管理
- **作用域划分**：
  - **用户级环境变量**（默认操作范围，避免频繁触发 UAC 提权）与 **系统级环境变量**（只读查看，修改时按需提权）。
  - **PATH 专项管理**：将冗长的 PATH 字符串拆分为结构化列表，支持拖拽/上下调整优先级、快捷置顶托管环境路径、自动检测重复路径与失效（不存在）路径。
  - **环境预设（Env Profiles）**：支持保存多套环境变量集合（例如“代理开启/关闭”、“测试环境配置”、“多套云凭证”），支持一键应用或快速切换。
- **安全保障**：
  - **自动快照与回滚**：每次写入系统/用户环境变量前，自动在本地 SQLite 中保存一份修改前快照，支持随时一键恢复。
  - **即时通知生效**：Windows 下写入注册表后自动广播 `WM_SETTINGCHANGE`，确保新打开的终端立即生效。

---

### 3.2 开发者实用工具箱（Dev Toolbox）

#### A. 端口检测与管理（Port Inspector）
- **实时扫描**：列出本机所有监听及活跃网络端口（TCP/UDP）、本地地址、端口号、状态、PID、进程名称、可执行文件路径。
- **快速检索与过滤**：支持按端口号、进程名、协议过滤；自动识别并标记由本工具箱启动的数据库/缓存/MQ 进程。
- **进程操作**：支持优雅终止进程与强制结束进程（含子进程树），提供常用开发端口冲突检测（如 3000、3306、5432、6379、8080）。

#### B. API 调试工具（API Client）
- **定位**：轻量、启动快、本地优先的接口调试工具，覆盖日常 90% 的 HTTP 调试需求。
- **一期核心能力**：
  - **请求构建**：支持 GET/POST/PUT/PATCH/DELETE/HEAD/OPTIONS；Query Params 表格编辑、Headers 管理、Body 支持（JSON、Form-URL-Encoded、Multipart 文件上传、Raw Text）、常用鉴权（Bearer Token、Basic Auth、API Key）。
  - **环境变量联动**：支持 `{{variable}}` 模板语法，可绑定独立的接口环境（Dev/Staging/Prod）。
  - **响应分析**：状态码、耗时拆解、响应体大小、Response Headers、JSON/XML/HTML 格式化与折叠、原始文本视图。
  - **本地管理**：自动记录请求历史、树形集合（Collection）管理、支持从 **cURL 命令一键导入**与导出为 cURL。
- **二期扩展**：WebSocket 调试、SSE（Server-Sent Events）流式响应查看、OpenAPI/Swagger 导入。

#### C. 数据库助手（Database Assistant）
- **核心亮点**：与本项目的“数据库/缓存服务管理”深度联动——本地托管运行的 MySQL、PostgreSQL、Redis 实例可**一键自动建立连接**，无需手动填写主机与端口；同时也支持连接任意远程实例。
- **关系型数据库能力（MySQL / PostgreSQL / SQLite）**：
  - 多连接配置管理（密码使用系统凭据库或本地加密存储）。
  - 数据库 / Schema / 表 / 视图 / 索引结构树浏览与建表语句（DDL）查看。
  - 表数据分页浏览、列排序、条件过滤、行级增删改（生成预览 SQL 后提交）。
  - SQL 查询编辑器：执行单条/选中 SQL、展示结果集表格、执行耗时与影响行数、查询历史记录。
  - 数据导出：查询结果或单表导出为 CSV / JSON / INSERT SQL。
- **Redis 助手能力**：
  - 切换 DB、Key 前缀树形分组与渐进式扫描（`SCAN`，禁止直接 `KEYS *` 阻塞服务）。
  - 支持常见数据类型查看与编辑（String、Hash、List、Set、ZSet）及 TTL 修改、Key 删除。
  - 内置简易命令终端（CLI）执行原生 Redis 命令。

---

## 4. 本地数据存储与目录规范

建议允许用户在首次启动时自定义数据根目录（Windows 默认避开带空格或中文路径，例如 `C:\DevTools` 或 `%LOCALAPPDATA%\DevTools`）：

```text
<DATA_ROOT>/
├── bin/                         # 统一加入 PATH 的入口目录（含 current 软链或 shims）
├── runtimes/                    # 编程语言本体，如 runtimes/node/22.12.0/
├── services/                    # 数据库/缓存/MQ 二进制，如 services/postgres/16.6/
├── data/                        # 服务数据目录（与二进制解耦），如 data/postgres/default/
├── configs/                     # 服务配置文件，如 configs/redis/default/redis.conf
├── logs/                        # 应用日志与各托管服务运行日志
├── cache/                       # 安装包下载缓存（可一键清理）
└── db/
    └── devtools.sqlite          # 应用元数据、API 集合/历史、数据库连接、环境变量快照
```

---

## 5. 技术选型清单

| 层次 | 推荐技术栈 | 选型说明 |
| :--- | :--- | :--- |
| **异步运行时** | `tokio` | Rust 事实标准，统一处理下载、进程管理、HTTP 请求与数据库 I/O |
| **本地元数据存储** | `sqlx` (SQLite) 或 `rusqlite` | 轻量、单文件、支持 Migration；存储历史、集合、快照与实例配置 |
| **HTTP / 下载引擎** | `reqwest` + `sha2` + `zip`/`tar`/`flate2` | 同时服务于版本包下载与 API 调试器 |
| **系统与端口检测** | `sysinfo` + `netstat2` + `windows-sys` | 获取端口占用、进程信息、CPU/内存监控及 Windows 注册表/Job Object |
| **数据库驱动** | `sqlx`（MySQL/Postgres/SQLite）+ `redis` | 纯 Rust 异步驱动，无需绑定本地 C 动态库，打包体积小且跨平台一致 |
| **第一阶段 UI 壳层** | **Tauri v2** + `tauri-specta` | 极低安装包体积，借助成熟 Web 生态快速落地 SQL 编辑器与 API 调试器 |
| **第二阶段纯 GPU UI** | **GPUI**（优先候选） / **iced** | [GPUI](https://codesource.io/blog/gpui-rust-ui-framework-zed-120-fps-gpu-architecture) 已独立为 Apache 2.0 仓库，具备原生 120 FPS 与显著更低的内存占用，非常适合重文本、高频交互的桌面开发工具 |

---

## 6. 分阶段开发路线图（Roadmap）

### Phase 0：基础骨架与解耦验证（1 ~ 2 周）
- 初始化 Cargo Workspace，搭建 `core`、`platform`、`app-service` 与 `apps/tauri-app`。
- 建立 SQLite Schema 与 Migration 机制、统一错误码与事件推送总线（EventBus）。
- 打通 `tauri-specta` 类型自动生成链路，验证“Rust 状态变更 -> 事件推送 -> 前端响应”闭环。

### Phase 1：MVP — 环境变量管理 + 语言版本管理 + 端口检测（3 ~ 4 周）
- **环境变量模块**：用户级变量读写、PATH 列表化编辑、重复/失效路径检测、快照备份与一键回滚。
- **语言版本模块**：实现 Manifest 解析、包下载校验解压、全局版本切换（首批落地 Node.js、Go、Python）。
- **端口检测模块**：实时端口列表、关键字检索、一键终止进程。

### Phase 2：服务管理（数据库 + 缓存/MQ）与项目级环境（3 ~ 4 周）
- **服务管理模块**：实现通用进程管理引擎（启动/停止/重启/探活/日志流），落地 MySQL、PostgreSQL、Redis 与 1 款消息队列（建议 NATS 或 RabbitMQ）。
- **项目级环境隔离**：实现 Shim 机制与目录配置文件解析，支持不同项目自动匹配不同语言版本。
- **服务组**：支持自定义服务组合一键启停。

### Phase 3：开发者工具箱完善（4 ~ 5 周）
- **API 调试工具**：完成 REST 请求构建、环境变量替换、响应格式化、历史/集合持久化与 cURL 导入导出。
- **数据库助手**：完成 MySQL/PostgreSQL/SQLite 连接管理、结构树、数据表浏览编辑、SQL 执行与导出；完成 Redis Key 扫描、多类型数据编辑与简易 CLI；打通与本地托管服务的“一键连接”。

### Phase 4：体验优化与纯 GPU 架构迁移（按需推进）
- 在 `apps/gpu-app` 中接入 `crates/app-service`，优先用纯 GPU 框架（如 GPUI）复刻“端口检测 + 服务管理”模块，验证零业务逻辑改动的迁移可行性与性能收益。
- 逐步攻克高复杂度组件（虚拟滚动大数据表、带语法高亮的 SQL/JSON 编辑器），完成全量切换。

---

## 7. 关键技术风险与应对策略

1. **未来迁移纯 GPU UI 的控件生态落差**
   - **风险**：API 调试器（JSON 编辑器）和数据库助手（SQL 语法高亮 + 万级数据表格虚拟滚动）在 Web 端有 Monaco/CodeMirror 等现成方案，但在纯 Rust GPU UI 中成熟组件较少，迁移成本最高。
   - **应对**：严格保持“逻辑在 Rust，渲染归前端”；进入 Phase 4 时采用**模块渐进迁移**策略，先迁列表/仪表盘类模块，最后攻克编辑器与数据网格。
2. **远程软件版本清单维护成本**
   - **风险**：若将语言和数据库下载地址硬编码在客户端中，每次上游发新版都需要重新发版。
   - **应对**：将版本清单抽离为独立的 Git 仓库或静态 JSON 托管（通过 GitHub Actions 定时抓取上游 Release 自动生成 Manifest），客户端启动时按需拉取并本地缓存。
3. **Windows 权限与安全软件拦截**
   - **风险**：修改系统级环境变量、创建符号链接、结束系统进程、运行未签名二进制（如 Shim）可能触发 UAC 弹窗或被杀毒软件误报。
   - **应对**：默认只操作用户级环境变量（`HKCU`）；目录链接优先使用无需管理员权限的 **NTFS Junction**；发布版本配置代码签名（如开源项目可申请 SignPath 免费签名）。
4. **托管服务的进程生命周期与孤儿进程**
   - **风险**：主程序关闭或崩溃时，已启动的 MySQL/Redis 是否应当随之退出。
   - **应对**：提供明确策略开关（默认“关闭窗口最小化到系统托盘，退出应用时可选择保持服务后台运行或全部安全停止”），并将托管服务的 PID 持久化，主程序重启后可重新接管（Re-attach）仍在运行的实例状态。
