# Teledesk

以 TDLib 为通信基础、Rust 为业务引擎、React 为交互界面的通用 Telegram 桌面管理平台。架构基准见 [docs/Architecture.md](docs/Architecture.md)。

当前进度：已完成 Git 仓库与 Rust Workspace 骨架（阶段 1 的 Rust 部分）。Tauri 2 桌面壳与 React 前端尚未接入，`rtdlib` / TDLib 原生库按规划在阶段 2 引入。

## 技术栈

| 层级 | 技术 |
|---|---|
| 桌面框架 | Tauri 2（待接入） |
| 前端 | React + TypeScript + Vite + shadcn/ui + Tailwind CSS |
| 后端 | Rust（Tokio，模块化单体） |
| Telegram | TDLib + rtdlib（阶段 2） |
| 存储 | SQLite + SQLx（WAL 模式） |
| 日志 | tracing + tracing-subscriber + 按天滚动文件 |

## 仓库结构

```text
teledesk/
├── docs/Architecture.md        # 架构基准文档
├── rust-toolchain.toml         # 工具链与组件
└── src-tauri/
    ├── Cargo.toml              # workspace + teledesk 可执行程序
    ├── Cargo.lock              # 依赖版本锁定（必须提交）
    ├── src/
    │   ├── main.rs             # 入口：参数、配置、日志、启动/关闭
    │   ├── commands/           # Tauri Command 层（占位）
    │   └── events/             # Tauri Event 桥接层（占位）
    └── crates/
        ├── app-core/           # 应用生命周期与模块装配
        ├── domain/             # 实体、领域事件、仓储端口
        ├── application/        # 应用服务与用例编排
        ├── telegram-adapter/   # 隔离 TDLib / rtdlib 的抽象边界
        ├── storage/            # SQLite 连接、迁移与仓储实现
        ├── event-bus/          # 进程内事件总线
        ├── scheduler/          # 定时调度
        ├── automation/         # 规则引擎（触发器/条件/动作）
        ├── forwarding/         # 转发计划、过滤与去重
        └── infrastructure/     # 配置、日志、目录、安全存储
```

## 模块依赖方向

```text
teledesk (bin)
└── app-core
    ├── application ──┬── domain
    │                 ├── telegram-adapter ── domain
    │                 ├── event-bus ── domain
    │                 ├── automation ── domain
    │                 └── forwarding ── domain
    ├── storage ── domain
    ├── scheduler ── domain
    └── infrastructure（不依赖内部 crate）
```

约束：

- `domain` 与 `infrastructure` 不依赖任何其他内部 crate。
- 业务模块只依赖 `domain` 的端口和 `telegram-adapter` 的抽象接口，不直接依赖 `rtdlib`。
- 仓储端口定义在 `domain::ports`，SQLite 实现位于 `storage`；`application` 不出现 SQL。
- `app-core` 唯一负责装配；`main.rs`、`commands`、`events` 不承载业务逻辑。
- 事件总线为有界 `broadcast`，消费过慢的订阅者会收到 `Lagged`，需自行决定重放或跳过。

## 开发命令

```powershell
cd src-tauri
cargo run                                  # 启动骨架程序，Ctrl+C 退出
cargo run -- --version                     # 版本
cargo run -- --config .\dev.toml           # 指定配置文件
cargo test --workspace                     # 单元与集成测试
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

## 运行数据目录

默认位置：

| 内容 | 路径 |
|---|---|
| 配置 | `%APPDATA%\Teledesk\config\config.toml` |
| 业务数据库 | `%LOCALAPPDATA%\Teledesk\data\teledesk.db` |
| 日志 | `%LOCALAPPDATA%\Teledesk\data\logs` |
| TDLib 账号数据 | `%LOCALAPPDATA%\Teledesk\data\tdlib\<account-id>` |

开发时可用 `TELEDESK_HOME` 指定根目录，配置、数据、日志、缓存会分别写入其下的 `config/`、`data/`、`logs/`、`cache/`。

## 实现约定

- 时间在 SQLite 中统一存 Unix 毫秒；`domain` 使用 `time::OffsetDateTime`。
- 前后端交换的 JSON 字段使用 camelCase，枚举值使用 snake_case。
- 数据库升级只能新增迁移文件，不修改已发布迁移。
- TDLib 数据库按账号隔离，与业务数据库分开存放。
- 日志不得包含验证码、密码、二步验证密码、API Hash 与敏感会话数据。
- 敏感凭据通过 `infrastructure::security::SecretStore` 端口访问；Windows DPAPI / Credential Manager 实现在阶段 2 提供。
- 依赖版本以 `src-tauri/Cargo.lock` 为准，升级依赖需单独评审。

## 后续步骤

1. 阶段 1 剩余：Tauri 2 桌面壳、React 前端、IPC 与事件桥接、基础 UI 布局。
2. 阶段 2：TDLib 原生库构建、`rtdlib` 接入、账号授权、多账号、更新接收。
3. 阶段 4：转发执行器、失败重试、持久化去重与转发日志。
4. 阶段 5：调度器装配、事件监控与统计。
