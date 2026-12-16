# Teledesk

以 TDLib 为通信基础、Rust 为业务引擎、React 为交互界面的通用 Telegram 桌面管理平台。架构基准见 [docs/Architecture.md](docs/Architecture.md)。

GitHub：https://github.com/wuyan19/teledesk · 下载：[Releases](https://github.com/wuyan19/teledesk/releases/latest) · 许可证：[MIT](LICENSE)

[![CI](https://github.com/wuyan19/teledesk/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/wuyan19/teledesk/actions/workflows/ci.yml)

当前进度：阶段 1 已完成（Workspace、SQLite、日志配置、Tauri 2 壳、React 界面、IPC 与事件桥接）。阶段 2 已完成：TDLib 1.8.70 动态加载、手机号 / 验证码 / 二步验证登录、验证码投递方式与重发倒计时、账号状态事件、未授权账号清理与删除、会话列表与消息历史（含离线缓存）、启动时会话恢复与文本消息发送。阶段 3 已完成：联系人同步与本地备注 / 标签、群组 / 频道简介与成员数、服务端消息搜索（离线回退本地索引）、媒体消息元数据与缩略图预览。阶段 4 已完成：转发映射、原生 / 复制策略、消息类型 / 关键词 / 发送者过滤、可见文本与隐藏链接目标替换（字面量 / 正则，含相册说明文字）、相册整组转发、环路拒绝、失败重试、持久化去重与转发日志。阶段 5 已完成：自动化规则按账号落地，收到消息时求值并执行原生转发或发送固定文本；定时触发规则自动托管为定时任务，支持一次性 / 周期任务、立即执行、启停、启动恢复、失败重试与执行记录；系统事件落库并按类型、账号、时间、关键词查询，支持保留清理；按级别、时间、关键词检索与导出按天滚动日志；运行概览展示最近 24 小时统计与错误告警。阶段 6 进行中：GitHub Actions CI 与发布流水线、应用内签名更新（检查 / 下载 / 安装 / 重启）与浅色 / 深色 / 跟随系统主题已接入；系统托盘、开机启动、备份恢复与多语言待接入。TDLib 接入方式见 [docs/Decisions.md](docs/Decisions.md)。

## 技术栈

| 层级 | 技术 |
|---|---|
| 桌面框架 | Tauri 2.13 + WebView2 |
| 前端 | React 19 + TypeScript + Vite + Tailwind CSS + TanStack Query + Zustand |
| 后端 | Rust（Tokio，模块化单体） |
| Telegram | TDLib 1.8.70（运行时动态加载 tdjson） |
| 存储 | SQLite + SQLx（WAL 模式） |
| 日志 | tracing + tracing-subscriber + 按天滚动文件 |

## 仓库结构

```text
teledesk/
├── .github/workflows/            # CI 与发布流水线
├── docs/Architecture.md          # 架构基准文档
├── docs/Decisions.md             # 实现决策（TDLib 接入方式等）
├── docs/Release.md               # 发布、凭据与自动更新流程
├── package.json                  # 工作区脚本：委托前端构建、驱动 Tauri CLI
├── pnpm-workspace.yaml           # pnpm 工作区（frontend）
├── pnpm-lock.yaml
├── frontend/                     # React 前端（feature-based）
│   ├── package.json
│   ├── index.html
│   ├── vite.config.ts / tsconfig.json
│   └── src/
│       ├── app/                  # App、路由、Provider
│       ├── components/           # 通用组件与布局
│       ├── features/             # 各业务模块页面
│       ├── lib/                  # IPC、事件、格式化、导航
│       ├── stores/               # Zustand 状态
│       ├── styles/               # Tailwind 主题与基础样式
│       └── types/                # 与后端 DTO 对应的类型
└── src-tauri/
    ├── Cargo.toml                # workspace + teledesk 可执行程序
    ├── Cargo.lock                # 依赖版本锁定（必须提交）
    ├── tauri.conf.json           # 窗口、CSP、资源与安装包配置
    ├── build.rs                  # Tauri 构建 + TDLib 原生库复制
    ├── capabilities/default.json
    ├── icons/                    # 应用图标（icon.svg 与 generate.py）
    ├── vendor/tdlib/             # TDLib 预编译库与说明
    ├── src/
    │   ├── main.rs               # 启动、窗口、关闭流程
    │   ├── commands/             # Tauri Command（仅 IPC 转换）
    │   └── events/               # 事件总线 → Tauri Event
    └── crates/
        ├── app-core/             # 应用生命周期与模块装配
        ├── domain/               # 实体、领域事件、仓储端口
        ├── application/          # 应用服务、登录编排与用例
        ├── telegram-adapter/     # tdjson 动态加载与 TDLib 协议隔离
        ├── storage/              # SQLite 连接、迁移与仓储实现
        ├── event-bus/            # 进程内事件总线
        ├── scheduler/            # 定时调度
        ├── automation/           # 规则引擎（触发器/条件/动作）
        ├── forwarding/           # 转发计划、过滤与去重
        └── infrastructure/       # 配置、日志、目录、安全存储
```

## 模块依赖方向

```text
teledesk (bin, Tauri)
└── app-core
    ├── application ──┬── domain
    │                 ├── telegram-adapter ── domain
    │                 ├── event-bus ── domain
    │                 ├── automation ── domain
    │                 ├── forwarding ── domain
    │                 └── scheduler ── domain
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
# 前端依赖（首次，工作区根目录执行）
pnpm install

# 桌面开发（Vite + Tauri 热更新）
pnpm tauri dev

# 仅前端浏览器预览：http://127.0.0.1:1420
pnpm dev

# 前端类型检查与构建
pnpm build

# 桌面安装包（NSIS）
pnpm tauri build

# Rust 检查与测试
cd src-tauri
cargo test --workspace
cargo test -p teledesk-telegram-adapter --test tdlib_session -- --ignored   # 真实 TDLib 客户端冒烟
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

根目录脚本只是工作区入口：`dev` / `build` 通过 pnpm filter 委托给 `frontend/`，`tauri` 指向 Tauri CLI。

## 发布与更新

- CI：`.github/workflows/ci.yml` 在 push / PR 上执行 Rust fmt、clippy、测试与前端类型检查 / 构建。
- 发布：推送 `v*` 标签触发 `.github/workflows/release.yml`，校验版本后构建签名 NSIS 安装包并创建草稿 Release。
- 更新：应用内「系统设置 → 版本与更新」从 GitHub Release 的 `latest.json` 检查更新，签名校验通过后下载安装。
- Telegram API ID / Hash 由仓库 Secrets 在编译期注入，不进入仓库；完整清单、本地构建方式与密钥轮换说明见 [docs/Release.md](docs/Release.md)。

## TDLib 原生库

- 版本：TDLib 1.8.70，Windows x64；文件与校验和记录在 [src-tauri/vendor/tdlib/README.md](src-tauri/vendor/tdlib/README.md)，路径为 `vendor/tdlib/x64/<version>/tdjson.dll`。
- 运行时动态加载：`telegram-adapter` 优先使用 `TELEDESK_TDJSON_PATH`，其次查找可执行文件目录的 `tdjson.dll`（开发构建由 `build.rs` 复制）。
- 发布构建：`tauri.conf.json` 的 `bundle.resources` 将其映射为 `tdjson.dll` 随安装包分发。
- 升级流程见 vendor 目录下的 README；版本常量在 `telegram-adapter::TDLIB_VERSION`。

## 运行数据目录

| 内容 | 路径 |
|---|---|
| 配置 | `%APPDATA%\Teledesk\config.toml` |
| 业务数据库 | `%LOCALAPPDATA%\Teledesk\teledesk.db` |
| 日志 | `%LOCALAPPDATA%\Teledesk\logs` |
| TDLib 账号数据 | `%LOCALAPPDATA%\Teledesk\tdlib\<account-id>` |

开发时可用 `TELEDESK_HOME` 指定根目录（其下 `config/`、`data/`、`logs/`、`cache/`），用 `TELEDESK_CONFIG` 指定配置文件；`TELEDESK_TDJSON_PATH` 可覆盖 `tdjson.dll` 路径。

## 代理

TDLib 不读取 Windows 系统代理，应用按以下顺序选择连接方式：

1. `config.toml` 的 `[proxy]`（显式配置优先）；
2. 未配置时读取 Windows「系统代理」——Clash 等工具打开「系统代理」即可；
3. 都没有则直连。

```toml
[proxy]
kind = "http"      # http 或 socks5
server = "127.0.0.1"
port = 7890
# username = ""
# password = ""
```

使用 TUN / 虚拟网卡模式的工具无需配置：系统代理关闭时应用直连，流量仍由 TUN 接管。当前生效的代理显示在「系统设置 → 运行信息 → 代理」。

## 界面结构

- 侧边栏按「概览 / 资源 / 自动化 / 系统」分组，对应架构第 4 章的 12 个业务模块。
- 运行概览：线路状态（账号隔离模型）、最近 24 小时统计、错误告警、实时事件流与定时任务概览。
- 账号管理：国家 / 地区选择 + 本地号码输入（或粘贴国际号码）→ 验证码 → 二步验证密码；验证码投递方式与重发倒计时可见，可删除账号并清理本地数据。
- 会话管理：账号切换、会话列表（按标题 / 用户名 / ID 过滤、按类型筛选）、最近消息双栏视图；可向前加载更早历史，群组 / 频道简介与成员数、当前会话或跨会话消息搜索；同步失败时回退本地缓存；在线账号可直接发送文本消息。
- 联系人：从 Telegram 同步姓名、用户名与电话；本地备注、标签只保存在本机，可删除本地记录。
- 频道管理：频道列表、简介与成员数、最近消息与发布（需账号具备权限）。
- 消息管理：跨会话搜索消息，展示类型、时间与媒体元数据；在线走服务端搜索，离线回退本地索引。
- 媒体消息：图片、贴纸、动画按需下载缩略图；文件、音视频展示文件名、大小、时长与分辨率。
- 消息转发：源会话到多个目标会话的映射；按类型、关键词、发送者过滤；原生 / 复制策略；可见文本与隐藏链接目标均可按字面量或正则替换（支持 `$1` 捕获组，替换留空即删除匹配内容），相册先整组转发再逐条编辑说明文字；启停、删除与最近转发记录（含尝试次数、替换告警与错误）。
- 自动化规则：规则归属账号；收到消息时按关键词（任一 / 全部）、消息类型、会话、发送者等条件求值，命中后按顺序执行原生转发或发送固定文本；可启停、删除，并查看每次命中的状态、动作摘要与错误。规则只对账号收到的消息求值，自己发出的消息不会触发，避免动作产生的新消息自激循环。
- 任务调度：定时触发的规则会自动生成托管任务，任务状态随规则启停同步；也可为只含发送文本动作的规则新建一次性或周期任务。支持立即执行、手动任务启停与删除，并查看每次执行的记录与错误。
- 事件监控：授权、连接、消息、转发、自动化与任务失败事件落库，可按事件类型、账号、时间范围与关键词查询，展开查看负载。
- 日志管理：按最低级别、时间范围与关键词检索按天滚动日志，并把当前筛选条件的原始行导出到日志目录的 `exports` 子目录。
- 界面使用 Telegram 品牌色系，支持浅色 / 深色 / 跟随系统切换；应用图标为蓝色渐变底上的白色隐形飞翼。主题变量集中在 `src/styles/index.css`。

## 实现约定

- 时间在 SQLite 中统一存 Unix 毫秒；领域模型对外 JSON 使用 RFC 3339，前端可直接 `Date` 解析。
- 前后端交换的 JSON 字段使用 camelCase，枚举值使用 snake_case。
- 数据库升级只能新增迁移文件，不修改已发布迁移。
- TDLib 数据库按账号隔离，与业务数据库分开存放。
- 日志不得包含验证码、密码、二步验证密码、API Hash 与敏感会话数据。
- 系统事件默认保留 7 天，可在配置文件 `[events]` 的 `retentionDays` 调整；事件监控查询与界面最多返回 500 条。
- 定时触发规则只能配置发送文本动作，不能配置消息条件；定时任务暂不支持转发映射类型。
- 敏感凭据通过 `infrastructure::security::SecretStore` 端口访问；Windows DPAPI / Credential Manager 尚未接入，当前不通过该端口写入生产凭据。
- 依赖版本以 `src-tauri/Cargo.lock` 与 `pnpm-lock.yaml` 为准，升级依赖需单独评审。

## 后续步骤

1. 阶段 6 剩余：系统托盘、开机启动、备份恢复、多语言与权限安全设置。
2. 阶段 4 可选补充：转发队列并发控制、失败记录手动重试、按目标会话限速。
3. 阶段 3 可选补充：媒体原图 / 文件下载与另存、频道统计、联系人备注导出。
