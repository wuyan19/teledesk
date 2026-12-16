//! 应用启动、运行与关闭流程。

use std::sync::Arc;
use std::time::Duration;

use teledesk_application::{LoginManager, TelegramSettings};
use teledesk_domain::DomainEvent;
use teledesk_event_bus::EventBus;
use teledesk_forwarding::ForwardPlanner;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::paths::AppPaths;
use teledesk_infrastructure::proxy::{self, ProxyKind};
use teledesk_scheduler::TokioScheduler;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::{TdlibProxy, TdlibProxyKind, TelegramClientRegistry};

use crate::context::{AppContext, Services};
use crate::error::CoreError;

/// 已启动的应用。
pub struct App {
    context: AppContext,
}

impl App {
    /// 装配并启动应用。
    pub async fn start(config: AppConfig, paths: AppPaths) -> Result<Self, CoreError> {
        paths.ensure()?;

        if config.telegram.api_id == 0 {
            tracing::warn!("未配置 Telegram API ID / API Hash，账号授权功能在阶段 2 完成后可用");
        }

        let database_path = config.database_file(&paths);
        let storage = SqliteStorage::connect(
            &database_path,
            Duration::from_millis(config.database.busy_timeout_ms),
            config.database.wal,
        )
        .await?;
        storage.migrate().await?;
        tracing::info!(database = %database_path.display(), "业务数据库已就绪");

        let events = Arc::new(EventBus::new(1024));
        let clients = Arc::new(TelegramClientRegistry::new());
        let scheduler = Arc::new(TokioScheduler::new());
        let planner = Arc::new(ForwardPlanner::new());
        let log_directory = config.log_directory(&paths);
        let services = Services::build(
            &storage,
            &events,
            &clients,
            &planner,
            &scheduler,
            &log_directory,
            config.events.retention_days,
        );

        let proxy_settings = proxy::resolve(config.proxy.as_ref());
        match &proxy_settings {
            Some(proxy) => tracing::info!(proxy = %proxy.describe(), "Telegram 连接使用代理"),
            None => tracing::info!("Telegram 连接使用直连（未检测到系统代理）"),
        }
        let proxy = proxy_settings.map(|proxy| TdlibProxy {
            kind: match proxy.kind {
                ProxyKind::Http => TdlibProxyKind::Http,
                ProxyKind::Socks5 => TdlibProxyKind::Socks5,
            },
            server: proxy.server,
            port: proxy.port,
            username: proxy.username,
            password: proxy.password,
        });

        let sessions = Arc::new(LoginManager::new(
            Arc::new(storage.accounts()),
            Arc::new(storage.chats()),
            Arc::new(storage.messages()),
            Arc::clone(&clients),
            Arc::clone(&events),
            TelegramSettings {
                api_id: config.telegram.api_id,
                api_hash: config.telegram.api_hash.clone(),
                tdlib_root: config.tdlib_root(&paths),
                proxy,
            },
        ));

        // 先订阅再恢复会话，启动期间的授权与连接事件也能进入事件监控。
        let event_log_task =
            crate::event_log::spawn(Arc::clone(&services.event_log), Arc::clone(&events));
        // 转发与自动化也先订阅，避免会话恢复期间到达的新消息没有监听者。
        let forward_task =
            crate::forward::spawn(Arc::clone(&services.forwarding), Arc::clone(&events));
        let rules_task = crate::rules::spawn(Arc::clone(&services.rules), Arc::clone(&events));
        sessions.restore_sessions().await;
        if let Err(error) = services.tasks.restore().await {
            tracing::error!(%error, "恢复定时任务失败");
        }

        let task_reconcile_task = crate::task_schedule::spawn(Arc::clone(&services.tasks));

        let context = AppContext {
            config,
            paths,
            events,
            storage: Arc::new(storage),
            clients,
            scheduler,
            sessions,
            services,
            forward_task,
            rules_task,
            event_log_task,
            task_reconcile_task,
        };

        context
            .events
            .publish_domain_event(DomainEvent::SystemStatus { ready: true })?;
        tracing::info!("应用装配完成");
        Ok(Self { context })
    }

    /// 应用上下文。
    #[must_use]
    pub fn context(&self) -> &AppContext {
        &self.context
    }

    /// 运行直至收到 Ctrl+C。
    pub async fn run_until_shutdown(&self) -> Result<(), CoreError> {
        tracing::info!("应用已就绪，按 Ctrl+C 退出");
        tokio::signal::ctrl_c().await?;
        Ok(())
    }

    /// 按顺序关闭：调度器 → Telegram 客户端 → 事件通知 → 数据库。
    pub async fn shutdown(&self) -> Result<(), CoreError> {
        tracing::info!("开始关闭应用");
        self.context.forward_task.abort();
        self.context.rules_task.abort();
        self.context.task_reconcile_task.abort();
        self.context.scheduler.shutdown();

        for (account_id, client) in self.context.clients.snapshot() {
            tracing::debug!(%account_id, "关闭 Telegram Client");
            client.close().await;
        }
        self.context.sessions.close_all().await;

        self.context
            .events
            .publish_domain_event(DomainEvent::SystemStatus { ready: false })?;
        self.context.event_log_task.abort();
        self.context.storage.close().await;
        tracing::info!("应用已关闭");
        Ok(())
    }
}
