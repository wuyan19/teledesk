//! 应用运行上下文与模块装配。

use std::sync::Arc;

use teledesk_application::{
    AccountService, ChatService, ContactService, ForwardService, LoginManager, MessageService,
    RuleService, TaskService,
};
use teledesk_event_bus::EventBus;
use teledesk_forwarding::ForwardPlanner;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::paths::AppPaths;
use teledesk_scheduler::TokioScheduler;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::TelegramClientRegistry;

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
}

impl Services {
    /// 基于存储与事件总线装配全部服务。
    #[must_use]
    pub fn build(
        storage: &SqliteStorage,
        events: &Arc<EventBus>,
        clients: &Arc<TelegramClientRegistry>,
        planner: &Arc<ForwardPlanner>,
    ) -> Self {
        let messages = Arc::new(MessageService::new(
            Arc::new(storage.messages()),
            Arc::clone(clients),
            Arc::clone(events),
        ));
        let rules = Arc::new(RuleService::new(
            Arc::new(storage.rules()),
            Arc::new(storage.accounts()),
            Arc::clone(&messages),
            Arc::clone(clients),
            Arc::clone(events),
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
            tasks: Arc::new(TaskService::new(Arc::new(storage.tasks()))),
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
}
