//! 应用运行上下文与模块装配。

use std::sync::Arc;

use teledesk_application::{
    AccountService, ChatService, ContactService, EventService, ForwardService, LogService,
    LoginManager, MessageService, RuleService, StatsService, TaskService,
};
use teledesk_event_bus::EventBus;
use teledesk_forwarding::ForwardPlanner;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::paths::AppPaths;
use teledesk_scheduler::TokioScheduler;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::TelegramClientRegistry;

use std::path::Path;

/// 已装配的应用服务。
pub struct Services {
    /// 账号服务。
    pub accounts: Arc<AccountService>,
    /// 会话服务。
    pub chats: Arc<ChatService>,
    /// 联系人服务。
    pub contacts: Arc<ContactService>,
    /// 消息服务。
    pub messages: Arc<MessageService>,
    /// 转发服务。
    pub forwarding: Arc<ForwardService>,
    /// 自动化规则服务。
    pub rules: Arc<RuleService>,
    /// 定时任务服务。
    pub tasks: Arc<TaskService>,
    /// 事件监控服务。
    pub event_log: Arc<EventService>,
    /// 日志检索与导出服务。
    pub logs: Arc<LogService>,
    /// 运行统计服务。
    pub stats: Arc<StatsService>,
}

impl Services {
    /// 基于存储与事件总线装配全部服务。
    #[must_use]
    pub fn build(
        storage: &SqliteStorage,
        events: &Arc<EventBus>,
        clients: &Arc<TelegramClientRegistry>,
        planner: &Arc<ForwardPlanner>,
        scheduler: &Arc<TokioScheduler>,
        log_directory: &Path,
        event_retention_days: u32,
    ) -> Self {
        let messages = Arc::new(MessageService::new(
            Arc::new(storage.messages()),
            Arc::clone(clients),
            Arc::clone(events),
        ));
        let event_log = Arc::new(EventService::new(
            Arc::new(storage.events()),
            event_retention_days,
        ));
        let rules = Arc::new(RuleService::new(
            Arc::new(storage.rules()),
            Arc::new(storage.accounts()),
            Arc::clone(&messages),
            Arc::clone(clients),
            Arc::clone(events),
        ));
        let tasks = Arc::new(TaskService::new(
            Arc::new(storage.tasks()),
            Arc::new(storage.rules()),
            Arc::new(storage.accounts()),
            Arc::clone(&messages),
            Arc::clone(scheduler),
            Arc::clone(events),
        ));
        let stats = Arc::new(StatsService::new(
            Arc::new(storage.accounts()),
            Arc::new(storage.chats()),
            Arc::new(storage.messages()),
            Arc::new(storage.forward()),
            Arc::new(storage.rules()),
            Arc::new(storage.tasks()),
            Arc::clone(&event_log),
        ));
        Self {
            accounts: Arc::new(AccountService::new(
                Arc::new(storage.accounts()),
                Arc::clone(events),
            )),
            chats: Arc::new(ChatService::new(
                Arc::new(storage.chats()),
                Arc::clone(clients),
            )),
            contacts: Arc::new(ContactService::new(
                Arc::new(storage.contacts()),
                Arc::clone(clients),
            )),
            messages,
            forwarding: Arc::new(ForwardService::new(
                Arc::new(storage.forward()),
                Arc::clone(planner),
                Arc::clone(clients),
                Arc::clone(events),
            )),
            rules,
            tasks,
            event_log,
            logs: Arc::new(LogService::new(log_directory.to_path_buf())),
            stats,
        }
    }
}

/// 应用上下文。Tauri command 层通过它访问服务，不直接访问存储或 TDLib。
pub struct AppContext {
    /// 应用配置。
    pub config: AppConfig,
    /// 应用目录。
    pub paths: AppPaths,
    /// 事件总线。
    pub events: Arc<EventBus>,
    /// SQLite 存储。
    pub storage: Arc<SqliteStorage>,
    /// 账号 Telegram 客户端注册表。
    pub clients: Arc<TelegramClientRegistry>,
    /// 定时任务调度器。
    pub scheduler: Arc<TokioScheduler>,
    /// 账号登录与 TDLib 会话管理。
    pub sessions: Arc<LoginManager>,
    /// 应用服务。
    pub services: Services,
    /// 转发事件订阅任务。
    pub forward_task: tokio::task::JoinHandle<()>,
    /// 自动化规则事件订阅任务。
    pub rules_task: tokio::task::JoinHandle<()>,
    /// 事件监控持久化任务。
    pub event_log_task: tokio::task::JoinHandle<()>,
    /// 定时规则核对任务。
    pub task_reconcile_task: tokio::task::JoinHandle<()>,
}
