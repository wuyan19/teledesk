//! 运行统计服务：为概览与错误告警聚合账号、会话、消息、转发、规则与任务数据。

use std::sync::Arc;

use serde::Serialize;
use teledesk_domain::{
    AccountRepository, ChatKind, ChatRepository, EventEnvelope, EventFilter, ForwardRepository,
    ForwardStats, MessageRepository, RuleRepository, TaskRepository, TaskStatus,
};
use time::{Duration, OffsetDateTime};

use crate::{AppError, EventService};

/// 统计窗口：最近 24 小时。
pub const STATS_WINDOW_HOURS: i64 = 24;
/// 概览中展示的最近错误条数。
const RECENT_ERROR_LIMIT: u32 = 10;

/// 运行概览数据。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsOverview {
    /// 统计窗口小时数。
    pub window_hours: i64,
    /// 已登记账号数。
    pub accounts_total: u64,
    /// 在线账号数。
    pub accounts_online: u64,
    /// 本地缓存会话数。
    pub chats_total: u64,
    /// 群组与超级群组数。
    pub groups_total: u64,
    /// 频道数。
    pub channels_total: u64,
    /// 窗口内写入本地索引的消息数。
    pub messages_recent: u64,
    /// 窗口内转发投递统计。
    pub forwards_recent: ForwardStats,
    /// 转发成功率（0–1）。
    pub forward_success_rate: f64,
    /// 自动化规则数。
    pub rules_total: u64,
    /// 定时任务数。
    pub tasks_total: u64,
    /// 已启用定时任务数。
    pub tasks_enabled: u64,
    /// 窗口内错误事件数。
    pub errors_recent: u64,
    /// 最近错误事件。
    pub recent_errors: Vec<EventEnvelope>,
}

/// 运行统计服务。
pub struct StatsService {
    accounts: Arc<dyn AccountRepository>,
    chats: Arc<dyn ChatRepository>,
    messages: Arc<dyn MessageRepository>,
    forward: Arc<dyn ForwardRepository>,
    rules: Arc<dyn RuleRepository>,
    tasks: Arc<dyn TaskRepository>,
    events: Arc<EventService>,
}

impl StatsService {
    /// 创建服务。
    #[must_use]
    pub fn new(
        accounts: Arc<dyn AccountRepository>,
        chats: Arc<dyn ChatRepository>,
        messages: Arc<dyn MessageRepository>,
        forward: Arc<dyn ForwardRepository>,
        rules: Arc<dyn RuleRepository>,
        tasks: Arc<dyn TaskRepository>,
        events: Arc<EventService>,
    ) -> Self {
        Self {
            accounts,
            chats,
            messages,
            forward,
            rules,
            tasks,
            events,
        }
    }

    /// 聚合最近 24 小时的运行概览。
    pub async fn overview(&self) -> Result<StatsOverview, AppError> {
        let now = OffsetDateTime::now_utc();
        let since = now - Duration::hours(STATS_WINDOW_HOURS);
        let accounts = self.accounts.list().await?;
        let accounts_total = accounts.len() as u64;
        let accounts_online = accounts
            .iter()
            .filter(|account| account.status == teledesk_domain::AccountStatus::Online)
            .count() as u64;

        let mut chats_total = 0_u64;
        let mut groups_total = 0_u64;
        let mut channels_total = 0_u64;
        let mut rules_total = 0_u64;
        for account in &accounts {
            let chats = self.chats.list_by_account(account.id).await?;
            chats_total += chats.len() as u64;
            groups_total += chats
                .iter()
                .filter(|chat| matches!(chat.kind, ChatKind::Group | ChatKind::Supergroup))
                .count() as u64;
            channels_total += chats
                .iter()
                .filter(|chat| chat.kind == ChatKind::Channel)
                .count() as u64;
            rules_total += self.rules.list(account.id).await?.len() as u64;
        }

        let messages_recent = self.messages.count_since(since).await?;
        let forwards_recent = self.forward.delivery_stats(since).await?;
        let tasks = self.tasks.list().await?;
        let tasks_total = tasks.len() as u64;
        let tasks_enabled = tasks
            .iter()
            .filter(|task| task.status == TaskStatus::Enabled)
            .count() as u64;

        let error_filter = EventFilter {
            event_types: vec![
                "system.error".to_owned(),
                "forward.failed".to_owned(),
                "automation.failed".to_owned(),
                "task.failed".to_owned(),
            ],
            since: Some(since),
            limit: RECENT_ERROR_LIMIT,
            ..EventFilter::default()
        };
        let errors_recent = self.events.count(error_filter.clone()).await?;
        let recent_errors = self.events.list(error_filter).await?;

        Ok(StatsOverview {
            window_hours: STATS_WINDOW_HOURS,
            accounts_total,
            accounts_online,
            chats_total,
            groups_total,
            channels_total,
            messages_recent,
            forwards_recent,
            forward_success_rate: forwards_recent.success_rate(),
            rules_total,
            tasks_total,
            tasks_enabled,
            errors_recent,
            recent_errors,
        })
    }
}
