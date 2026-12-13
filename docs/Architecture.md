# Telegram Management Platform
## 技术架构与模块设计规范

**文档版本：** V1.0  
**编写日期：** 2026-12-10  
**项目类型：** 跨平台 Telegram 桌面管理平台  
**首选运行平台：** Windows  
**技术架构：** Modular Monolith（模块化单体）

---

# 1. 项目定位

## 1.1 项目目标

构建一款基于 Telegram 官方客户端技术体系的通用管理平台，而不是单一的消息转发工具。

平台以 Telegram 用户账号为核心，通过 TDLib 提供 Telegram 通信能力，在此基础上构建账号管理、群组管理、频道管理、消息管理、自动化任务和消息转发等功能。

项目需要具备良好的模块化设计，使后续新增功能时不需要大规模修改已有模块。

## 1.2 核心设计原则

1. **通用性：** 消息转发只是一个业务模块，不能成为整个系统的核心架构。
2. **模块化：** 每项业务具有独立的模块边界和职责。
3. **低耦合：** Telegram 通信层、业务层、存储层、UI 层相互独立。
4. **事件驱动：** 通过统一事件机制传递 Telegram 更新和业务事件。
5. **可扩展：** 支持未来增加机器人账号、更多自动化能力和插件。
6. **安全性：** 账号授权信息、会话数据、敏感配置必须妥善保护。
7. **可维护：** 优先使用成熟生态，避免不必要的底层重复实现。

# 2. 技术选型

## 2.1 总体技术栈

| 层级 | 技术 | 用途 |
|---|---|---|
| 桌面框架 | Tauri 2 | 桌面应用容器 |
| 前端框架 | React | UI 组件及页面 |
| 开发语言 | TypeScript | 前端类型系统 |
| 构建工具 | Vite | 前端构建 |
| UI 组件 | shadcn/ui | 基础 UI 组件 |
| UI 样式 | Tailwind CSS | 样式系统 |
| 图标 | Lucide | 图标库 |
| 路由 | React Router | 页面路由 |
| 状态管理 | Zustand | 全局状态管理 |
| 服务端状态 | TanStack Query | 数据请求和缓存 |
| 表格 | TanStack Table | 数据表格 |
| 表单 | React Hook Form + Zod | 表单及验证 |
| 后端语言 | Rust | 业务逻辑 |
| 异步运行时 | Tokio | 异步任务 |
| Telegram SDK | rtdlib | Rust TDLib 封装 |
| Telegram 核心 | TDLib | 官方 Telegram 客户端库 |
| 序列化 | Serde | 数据序列化 |
| 数据库 | SQLite | 本地持久化 |
| 数据访问 | SQLx | 异步数据库访问 |
| 日志 | tracing | 结构化日志 |
| 错误处理 | anyhow + thiserror | 错误处理 |
| 配置 | TOML | 应用配置 |

## 2.2 Telegram 通信技术

采用：

- Telegram TDLib
- Rust rtdlib
- TDLib JSON / 原生接口封装

TDLib 是 Telegram 官方维护的跨平台客户端库，负责底层网络通信、加密、数据存储和更新同步。

rtdlib 作为 Rust 侧的封装依赖，避免项目自行维护大量 FFI 类型和接口。

需要注意：

- 固定 rtdlib 与 TDLib 的兼容版本。
- 将 TDLib 原生库的构建和发布纳入项目构建流程。
- 不直接将第三方 SDK 类型暴露给业务模块。
- 通过内部 Telegram Adapter 隔离底层 SDK。
- TDLib 更新时统一处理 API 类型兼容问题。

参考：
- https://core.telegram.org/tdlib
- https://github.com/fewensa/rtdlib
- https://core.telegram.org/tdlib/docs/td__json__client_8h.html

## 2.3 前端技术选型

采用 React + TypeScript + shadcn/ui。

选择理由：

- React 生态成熟。
- shadcn/ui 组件适合构建现代化桌面管理软件。
- Tailwind CSS 便于实现统一设计系统。
- TanStack 系列适合复杂数据管理。
- 前端与 Rust 后端可以通过 Tauri IPC 清晰分离。

# 3. 总体架构

## 3.1 架构设计

采用模块化单体架构，不在第一阶段引入微服务。

整体分为五个层次：

1. Presentation Layer：界面展示层。
2. Application Layer：应用服务层。
3. Domain Layer：业务领域层。
4. Infrastructure Layer：基础设施层。
5. Telegram Integration Layer：Telegram 集成层。

各层职责：

| 层级 | 主要职责 |
|---|---|
| Presentation | 页面、组件、交互 |
| Application | 用例编排、业务流程 |
| Domain | 业务规则、实体、领域事件 |
| Infrastructure | 数据库、日志、文件、任务调度 |
| Telegram Integration | TDLib、账号连接、消息收发 |

## 3.2 系统架构图

```text
┌──────────────────────────────────────────────┐
│                 React Frontend               │
│                                              │
│ Dashboard │ Accounts │ Chats │ Messages      │
│ Forward   │ Rules    │ Tasks │ Settings      │
└──────────────────────┬───────────────────────┘
                       │
                  Tauri IPC
                       │
┌──────────────────────▼───────────────────────┐
│                 Rust Backend                 │
│                                              │
│              Application Layer               │
│                                              │
│  AccountService  ChatService  MessageService │
│  ForwardService  RuleService  TaskService    │
│                                              │
├──────────────────────────────────────────────┤
│                  Domain Layer                │
│                                              │
│  Account  Chat  Message  Mapping  Rule       │
│  Event    Task  Permission                  │
│                                              │
├──────────────────────────────────────────────┤
│               Infrastructure Layer           │
│                                              │
│  SQLite │ EventBus │ Scheduler │ Logger      │
│  Storage│ Config   │ Security  │ Cache       │
│                                              │
├──────────────────────────────────────────────┤
│             Telegram Integration             │
│                                              │
│            Telegram Adapter                  │
│                      │                       │
│                 rtdlib                       │
│                      │                       │
│                   TDLib                      │
└──────────────────────┬───────────────────────┘
                       │
                  Telegram API
```

## 3.3 关键架构约束

- React 不允许直接调用 TDLib。
- 业务模块不允许直接依赖 rtdlib。
- 所有 Telegram 操作必须通过 Telegram Adapter。
- 所有业务模块通过 Application Service 暴露能力。
- 数据库访问必须经过 Repository。
- 模块之间优先通过接口和领域事件通信。
- TDLib 更新接收必须集中管理，保持更新处理顺序。
- 长时间运行的后台任务不能依赖前端页面生命周期。

# 4. 项目模块划分

建议将整个系统划分为以下业务模块。

## 4.1 系统核心模块

### 01. Account Management（账号管理）

负责 Telegram 用户账号的生命周期。

功能：

- 添加 Telegram 账号。
- 手机号授权。
- 验证码登录。
- 二步验证密码。
- 登录状态管理。
- 账号注销。
- 多账号管理。
- 账号切换。
- 账号连接状态监控。

设计要求：

每个 Telegram 账号拥有独立的 TDLib Client 实例和独立的数据目录。

不同账号之间的数据、会话和业务操作必须隔离。

### 02. Chat Management（会话及群组管理）

负责 Telegram 会话资源管理。

支持：

- 私聊。
- 群组。
- 超级群组。
- 频道。
- 机器人会话。

功能：

- 获取会话列表。
- 搜索会话。
- 会话分类。
- 会话置顶状态。
- 会话基本信息。
- 群组及频道详情。
- 会话未读状态。
- 会话归档。

注意：群组、超级群组、频道在 TDLib 中有不同的数据结构，内部需要统一抽象，同时保留原始类型信息。

### 03. Message Management（消息管理）

负责消息相关的通用操作。

功能：

- 消息监听。
- 消息发送。
- 消息转发。
- 消息编辑。
- 消息删除。
- 消息搜索。
- 历史消息读取。
- 消息类型识别。
- 消息状态跟踪。

支持的消息类型：

- 文本。
- 图片。
- 视频。
- 文件。
- 音频。
- 语音。
- 动画。
- 贴纸。
- 联系人。
- 位置。
- 投票。
- 服务消息。

消息模型需要保留 Telegram 原始消息 ID、会话 ID、账号 ID 和消息类型。

### 04. Contact Management（联系人管理）

功能：

- 联系人列表。
- 联系人搜索。
- 联系人详情。
- 联系人同步。
- 联系人备注及本地标签。
- 联系人分类。

联系人操作必须遵循 Telegram API 的权限和限制。

### 05. Channel Management（频道管理）

功能：

- 频道列表。
- 频道详情。
- 频道消息查看。
- 频道消息发布。
- 频道消息管理。
- 频道统计信息（以 Telegram 实际提供的 API 能力为准）。

频道管理与群组管理应保持独立模块，但可以复用会话和消息领域模型。

## 4.2 自动化模块

### 06. Message Forwarding（消息转发）

这是第一阶段优先开发的业务模块。

功能：

- 源群与目标群映射。
- 一对一映射。
- 一对多映射。
- 多对一映射。
- 多对多映射。
- 消息类型过滤。
- 关键词过滤。
- 用户过滤。
- 消息内容替换。
- 消息转发记录。
- 失败重试。
- 重复消息去重。
- 转发启停控制。

设计要求：

转发模块只负责转发业务规则，不直接负责 Telegram 网络通信。

### 07. Automation Rules（自动化规则）

为后续通用自动化功能预留。

功能：

- 事件触发规则。
- 条件判断。
- 动作执行。
- 关键词匹配。
- 消息类型判断。
- 会话匹配。
- 用户匹配。
- 多条件组合。
- 规则启用和停用。
- 规则执行记录。

规则执行采用：

```text
Event
  ↓
Trigger
  ↓
Condition
  ↓
Action
  ↓
Execution Result
```

第一阶段只实现基础触发器、条件和动作，不急于开发完整可视化工作流编辑器。

### 08. Task Scheduler（任务调度）

功能：

- 定时任务。
- 周期性任务。
- 延迟任务。
- 任务暂停。
- 任务恢复。
- 任务执行记录。
- 失败重试。

与自动化规则分离，调度器负责时间和任务生命周期，规则引擎负责业务判断。

## 4.3 系统管理模块

### 09. Dashboard（运行概览）

展示：

- Telegram 账号数量。
- 在线账号数量。
- 群组及频道数量。
- 今日接收消息数。
- 今日转发消息数。
- 转发成功率。
- 任务运行情况。
- 最近错误。
- 系统运行状态。

### 10. Event Monitor（事件监控）

统一展示系统事件：

- 账号授权状态变化。
- Telegram 连接状态变化。
- 新消息到达。
- 消息发送成功或失败。
- 转发任务执行。
- 自动化规则触发。
- 系统异常。

### 11. Logging（日志管理）

日志分类：

- Application Log。
- Telegram Log。
- Account Log。
- Forward Log。
- Automation Log。
- Error Log。

支持：

- 日志级别过滤。
- 时间范围过滤。
- 关键词搜索。
- 日志导出。
- 日志轮转。

禁止记录账号密码、验证码、二步验证密码及敏感会话数据。

### 12. Settings（系统设置）

包括：

- 基础设置。
- Telegram API 配置。
- 账号数据目录。
- 数据库设置。
- 日志设置。
- 代理设置。
- 网络设置。
- 启动设置。
- 安全设置。
- 关于及版本信息。

# 5. Rust 后端模块设计

建议采用 Workspace 组织 Rust 项目。

```text
src-tauri/
├── Cargo.toml
├── tauri.conf.json
│
├── crates/
│   ├── app-core/
│   ├── domain/
│   ├── application/
│   ├── telegram-adapter/
│   ├── storage/
│   ├── event-bus/
│   ├── scheduler/
│   ├── automation/
│   ├── forwarding/
│   └── infrastructure/
│
└── src/
    ├── main.rs
    ├── commands/
    ├── events/
    └── bootstrap.rs
```

## 5.1 模块职责

| Crate | 职责 |
|---|---|
| app-core | 应用生命周期及模块装配 |
| domain | 实体、值对象、领域事件 |
| application | 应用服务和业务用例 |
| telegram-adapter | TDLib 和 rtdlib 封装 |
| storage | SQLite 和 Repository |
| event-bus | 内部事件总线 |
| scheduler | 定时任务管理 |
| automation | 自动化规则引擎 |
| forwarding | 消息转发业务 |
| infrastructure | 日志、配置、文件、安全 |

Tauri 的 commands 层只负责 IPC 参数转换和调用 Application Service，不应该在其中直接实现业务逻辑。

## 5.2 Telegram Adapter 设计

对底层 rtdlib 做二次封装。

建议提供统一接口：

```rust
trait TelegramClient {
    async fn connect(&self) -> Result<()>;

    async fn authorize(&self) -> Result<()>;

    async fn get_chats(&self) -> Result<Vec<Chat>>;

    async fn get_messages(
        &self,
        chat_id: i64,
        limit: usize,
    ) -> Result<Vec<Message>>;

    async fn send_message(
        &self,
        chat_id: i64,
        text: &str,
    ) -> Result<Message>;

    async fn forward_messages(
        &self,
        request: ForwardRequest,
    ) -> Result<()>;

    async fn close(&self) -> Result<()>;
}
```

以上为内部抽象接口示意，实际方法应根据所固定版本的 rtdlib API 适配。

Telegram Adapter 还需要提供：

- Client Manager。
- Authorization Manager。
- Update Receiver。
- Request Dispatcher。
- Request/Response Correlation。
- Error Mapping。
- Media Manager。

每个账号使用独立的 Client Context。

## 5.3 TDLib 更新处理机制

TDLib 采用异步请求和更新机制。

建议：

```text
TDLib Client
     │
     ▼
Update Receiver
     │
     ▼
Update Dispatcher
     │
     ▼
Internal Event Bus
     │
     ├── Message Module
     ├── Account Module
     ├── Chat Module
     ├── Forward Module
     └── Automation Module
```

注意：

1. TDLib 接收线程必须避免并发调用 receive。
2. 按照接收顺序处理 TDLib 更新。
3. 使用请求 ID 或 @extra 关联请求与响应。
4. 不允许业务模块自行创建额外的 TDLib 接收循环。
5. 避免阻塞接收线程执行耗时业务。
6. 通过有界队列和背压机制控制消息处理压力。

# 6. 前端模块设计

建议：

```text
src/
├── app/
│   ├── App.tsx
│   ├── router.tsx
│   └── providers.tsx
│
├── components/
│   ├── layout/
│   ├── common/
│   ├── data-table/
│   └── feedback/
│
├── features/
│   ├── dashboard/
│   ├── accounts/
│   ├── chats/
│   ├── contacts/
│   ├── channels/
│   ├── messages/
│   ├── forwarding/
│   ├── automation/
│   ├── scheduler/
│   ├── monitoring/
│   ├── logs/
│   └── settings/
│
├── hooks/
├── lib/
│   ├── tauri.ts
│   ├── events.ts
│   └── utils.ts
│
├── stores/
├── types/
└── styles/
```

前端采用 Feature-based 组织方式。

每个业务模块独立维护：

- 页面。
- 组件。
- Hooks。
- API 调用。
- TypeScript 类型。
- 状态管理。

前端不应该重复实现后端业务规则。

# 7. 前后端通信规范

## 7.1 请求调用

使用 Tauri Command。

例如：

```text
account.list
account.login
account.logout

chat.list
chat.get_detail

message.send
message.search

forward.create_mapping
forward.update_mapping
forward.start
forward.stop

task.list
task.create
```

实际实现中使用 Rust 函数命名和 Tauri Command 注册，前端可以通过统一封装提供上述业务 API。

## 7.2 事件推送

使用 Tauri Event。

例如：

```text
telegram://authorization
telegram://connection

message://new
message://updated

forward://started
forward://completed
forward://failed

automation://triggered
automation://failed

system://error
system://status
```

事件应采用统一结构：

```json
{
  "event_id": "uuid",
  "event_type": "message.new",
  "timestamp": 0,
  "account_id": "account-id",
  "payload": {}
}
```

事件应有明确的数据版本，避免前后端升级时产生兼容问题。

高频消息事件应考虑批量推送和节流，避免大量 IPC 消息影响 UI 性能。

# 8. 数据存储设计

第一阶段使用 SQLite。

建议采用 SQLx，并启用 WAL 模式。

主要数据表：

| 表名 | 用途 |
|---|---|
| accounts | Telegram 账号 |
| account_sessions | 账号本地会话元数据 |
| chats | 会话基本信息 |
| contacts | 联系人 |
| messages | 本地消息索引及必要元数据 |
| forward_mappings | 转发映射 |
| forward_rules | 转发规则 |
| forward_logs | 转发执行记录 |
| automation_rules | 自动化规则 |
| scheduled_tasks | 定时任务 |
| task_executions | 任务执行记录 |
| app_settings | 应用配置 |
| system_events | 系统事件 |

数据设计原则：

1. Telegram 原始 ID 必须保留。
2. 账号 ID 必须成为多账号数据隔离的重要维度。
3. 对高频查询字段建立索引。
4. 不应默认将全部 Telegram 历史消息复制到 SQLite。
5. TDLib 自身数据库和应用业务数据库分开管理。
6. 数据库升级必须通过 Migration。
7. 大型媒体文件采用文件存储，数据库保存索引和路径。

## 8.1 敏感数据保护

- TDLib 数据目录按账号隔离。
- TDLib 数据库加密密钥不能明文保存在普通配置文件中。
- Windows 优先使用 Credential Manager / DPAPI 保护密钥。
- 不记录验证码、密码、API Hash 和敏感会话数据。
- 账号退出时按照用户选择清理本地会话数据。
- 提供数据备份与恢复能力。

# 9. 多账号架构

虽然第一阶段可以只使用一个账号，但架构必须从一开始支持多个账号。

```text
Account Manager
      │
      ├── Account A
      │     └── TDLib Client A
      │
      ├── Account B
      │     └── TDLib Client B
      │
      └── Account C
            └── TDLib Client C
```

每个账号：

- 独立 Client。
- 独立授权状态。
- 独立 TDLib 数据目录。
- 独立更新接收上下文。
- 独立账号资源和权限状态。

不同账号可以共享业务模块，但不能混淆各自的 Telegram 身份和数据。

# 10. 消息转发业务设计

转发模块应建立在通用消息系统之上。

```text
Telegram Update
       │
       ▼
Message Service
       │
       ▼
Forward Engine
       │
       ├── Mapping Lookup
       ├── Rule Evaluation
       ├── Message Filtering
       ├── Duplicate Detection
       └── Target Resolution
       │
       ▼
Telegram Adapter
       │
       ▼
Target Chat
       │
       ▼
Forward Log
```

## 10.1 转发映射模型

一个映射至少包含：

- 映射 ID。
- 所属账号。
- 源会话 ID。
- 目标会话 ID。
- 映射状态。
- 过滤规则。
- 创建时间。
- 更新时间。

一条映射可以有多个目标会话。

## 10.2 可靠性设计

- 转发失败重试。
- 幂等处理。
- 消息重复检测。
- 目标账号权限检查。
- 失败原因记录。
- 任务暂停和恢复。
- 发送频率控制。
- 遵循 Telegram API 限流和使用政策。

需要明确：原生转发、复制内容后重新发送是不同的操作，应当作为不同的转发策略处理，并保留 Telegram 的消息属性及来源信息。

# 11. 系统生命周期与后台运行

后台服务不应该依赖 React 页面是否打开。

应用启动：

```text
Application Startup
       │
       ▼
Initialize Configuration
       │
       ▼
Initialize Database
       │
       ▼
Initialize Event Bus
       │
       ▼
Initialize Telegram Clients
       │
       ▼
Restore Account States
       │
       ▼
Start Scheduler
       │
       ▼
Start Business Services
       │
       ▼
Application Ready
```

应用关闭：

- 停止接收新的业务任务。
- 暂停调度器。
- 处理或持久化待执行任务。
- 正常关闭 Telegram Client。
- 等待关键任务退出。
- 关闭数据库。
- 写入最终运行状态。

后续可以增加 Windows 系统托盘、最小化后台运行和开机启动功能。

# 12. 开发阶段规划

建议分为六个阶段。

## Phase 1：基础框架

目标：建立可运行的桌面应用。

- Tauri 2 初始化。
- React + TypeScript 初始化。
- Rust Workspace。
- SQLite 初始化。
- 日志系统。
- 配置管理。
- 前后端 IPC。
- 基础 UI 布局。

交付结果：能够正常启动、关闭、读取配置和操作数据库的桌面程序。

## Phase 2：Telegram 核心

目标：完成 Telegram 用户账号接入。

- TDLib 原生库构建。
- rtdlib 接入。
- Windows 动态库加载。
- 账号授权。
- 多账号管理。
- TDLib 更新接收。
- 会话列表。
- 消息监听。

交付结果：可以登录 Telegram 用户账号并实时监听群组消息。

## Phase 3：通用管理

目标：构建基础管理能力。

- 群组管理。
- 频道管理。
- 联系人管理。
- 消息查看。
- 消息发送。
- 消息搜索。
- 消息历史记录。

交付结果：具备基本 Telegram 管理能力。

## Phase 4：消息转发

目标：实现完整的多群消息转发。

- 多群映射。
- 转发规则。
- 消息过滤。
- 媒体消息处理。
- 失败重试。
- 去重机制。
- 转发日志。

交付结果：能够长期运行的多群转发系统。

## Phase 5：自动化和监控

目标：扩展平台能力。

- 自动化规则引擎。
- 定时任务。
- 事件监控。
- 系统统计。
- 运行日志。
- 错误告警。

交付结果：具备自动化管理能力。

## Phase 6：产品化

目标：完善软件体验和交付能力。

- Windows 安装包。
- 自动更新。
- 系统托盘。
- 开机启动。
- 数据备份恢复。
- 多语言。
- 主题切换。
- 权限和安全设置。
- 性能优化。

# 13. 非功能性要求

| 项目 | 要求 |
|---|---|
| 平台 | 第一阶段 Windows 10/11 |
| 架构 | x64 优先，预留 ARM64 |
| 账号 | 支持多个 Telegram 用户账号 |
| 运行 | 后台持续运行 |
| 稳定性 | 网络中断后支持恢复 |
| 数据 | 本地持久化 |
| 安全 | 敏感凭据保护 |
| 日志 | 结构化日志和轮转 |
| 扩展性 | 业务模块独立 |
| 国际化 | 预留多语言支持 |
| 可维护性 | 固定依赖版本和数据库迁移 |

# 14. 第一阶段暂不实现的功能

为了避免项目初期过度复杂，以下功能只预留扩展接口：

- 完整可视化自动化工作流。
- 复杂插件市场。
- 多设备远程管理。
- Web 管理后台。
- 远程服务端部署。
- 大规模历史消息索引。
- 完整 Telegram 客户端替代功能。
- 复杂数据分析。

这些功能应根据实际需求逐步增加。

# 15. 最终技术决策

| 项目 | 最终决定 |
|---|---|
| 产品定位 | Telegram 通用管理平台 |
| 桌面框架 | Tauri 2 |
| 前端 | React + TypeScript |
| UI | shadcn/ui + Tailwind CSS |
| 后端 | Rust |
| Telegram | TDLib |
| Rust 封装 | fewensa/rtdlib |
| 异步运行时 | Tokio |
| 数据库 | SQLite + SQLx |
| 状态管理 | Zustand |
| 数据请求 | TanStack Query |
| 事件机制 | Tokio Channel + Tauri Event |
| 架构 | 模块化单体 |
| 业务设计 | 分层架构 + 事件驱动 |
| 第一阶段目标 | Telegram 账号管理与消息监听 |

# 16. 项目开发约束

后续开发必须遵守以下约束：

1. 不允许把 Telegram 消息转发逻辑直接写在 TDLib 接收循环中。
2. 不允许前端直接操作数据库或 TDLib。
3. 不允许业务模块直接依赖 rtdlib。
4. 不允许将所有业务逻辑堆积在 Tauri Commands 中。
5. 不允许将 Telegram 原生数据结构直接作为所有业务模块的公共数据模型。
6. 不允许将账号数据、业务数据和日志混在同一个存储模块中。
7. 不允许因为增加新功能而随意修改其他模块的职责。
8. 所有新增模块必须明确接口、数据模型和依赖方向。
9. 所有关键业务操作必须具备日志和错误处理。
10. 所有重要版本和原生依赖必须固定并记录兼容关系。

---

**最终目标：**

构建一个以 Telegram 账号为核心、以 TDLib 为通信基础、以 Rust 为业务引擎、以 React 为交互界面的通用 Telegram 桌面管理平台。

消息转发是第一个落地业务，但整个架构必须能够自然扩展到账号、群组、频道、联系人、消息、自动化和任务管理等领域。

**本文件作为项目 V1.0 技术架构基准，后续代码实现应以此为基础。**
