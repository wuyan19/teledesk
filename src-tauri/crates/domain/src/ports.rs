//! 仓储端口（Repository traits）。
//!
//! 端口定义在领域层，实现位于 `teledesk-storage`。这样业务模块只依赖接口，
//! 不依赖 SQLite / SQLx（架构 3.3：数据库访问必须经过 Repository）。

use async_trait::async_trait;

use crate::{
    Account, AccountId, AutomationRule, Chat, ChatId, Contact, DomainError, EventEnvelope,
    EventFilter, ForwardLog, ForwardMapping, ForwardStats, MappingId, Message, MessageId,
    RuleExecution, RuleId, ScheduledTask, TaskExecution, TaskId, UserId,
};

/// 账号仓储。
#[async_trait]
pub trait AccountRepository: Send + Sync {
    /// 列出全部账号。
    async fn list(&self) -> Result<Vec<Account>, DomainError>;
    /// 按标识查询账号。
    async fn find(&self, id: AccountId) -> Result<Option<Account>, DomainError>;
    /// 新增或更新账号。
    async fn save(&self, account: &Account) -> Result<(), DomainError>;
    /// 删除账号，返回是否确实删除。
    async fn delete(&self, id: AccountId) -> Result<bool, DomainError>;
}

/// 会话仓储。
#[async_trait]
pub trait ChatRepository: Send + Sync {
    /// 列出指定账号的会话。
    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Chat>, DomainError>;
    /// 查询单个会话。
    async fn find(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
    ) -> Result<Option<Chat>, DomainError>;
    /// 新增或更新会话。
    async fn upsert(&self, chat: &Chat) -> Result<(), DomainError>;
}

/// 消息仓储（仅保存索引与必要元数据，不复制全部历史消息）。
#[async_trait]
pub trait MessageRepository: Send + Sync {
    /// 写入消息索引。
    async fn append(&self, message: &Message) -> Result<(), DomainError>;
    /// 查询单条消息。
    async fn find(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        message_id: MessageId,
    ) -> Result<Option<Message>, DomainError>;
    /// 按会话读取最近的若干条消息。
    async fn list_by_chat(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError>;
    /// 在会话内按关键词搜索。
    async fn search(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError>;
    /// 在账号的本地消息索引中跨会话搜索。
    async fn search_account(
        &self,
        account_id: AccountId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError>;
    /// 统计指定时间之后写入本地索引的消息数量。
    async fn count_since(&self, since: time::OffsetDateTime) -> Result<u64, DomainError>;
}

/// 联系人仓储。
#[async_trait]
pub trait ContactRepository: Send + Sync {
    /// 列出账号联系人。
    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Contact>, DomainError>;
    /// 查询单个联系人。
    async fn find(
        &self,
        account_id: AccountId,
        user_id: UserId,
    ) -> Result<Option<Contact>, DomainError>;
    /// 新增或更新联系人。
    async fn upsert(&self, contact: &Contact) -> Result<(), DomainError>;
    /// 删除联系人。
    async fn delete(&self, account_id: AccountId, user_id: UserId) -> Result<bool, DomainError>;
}

/// 转发映射与转发记录仓储。
#[async_trait]
pub trait ForwardRepository: Send + Sync {
    /// 列出账号的转发映射。
    async fn list_mappings(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<ForwardMapping>, DomainError>;
    /// 按标识查询映射。
    async fn find_mapping(&self, id: MappingId) -> Result<Option<ForwardMapping>, DomainError>;
    /// 新增或更新映射。
    async fn save_mapping(&self, mapping: &ForwardMapping) -> Result<(), DomainError>;
    /// 删除映射。
    async fn delete_mapping(&self, id: MappingId) -> Result<bool, DomainError>;
    /// 追加转发记录。
    async fn append_log(&self, log: &ForwardLog) -> Result<(), DomainError>;
    /// 读取映射的转发记录。
    async fn list_logs(
        &self,
        mapping_id: MappingId,
        limit: u32,
    ) -> Result<Vec<ForwardLog>, DomainError>;
    /// 是否已有成功投递记录，用于跨重启幂等。
    async fn has_delivered(
        &self,
        mapping_id: MappingId,
        message_id: MessageId,
        target_chat_id: ChatId,
    ) -> Result<bool, DomainError>;
    /// 相册是否已成功投递到目标会话。
    async fn has_delivered_album(
        &self,
        mapping_id: MappingId,
        source_chat_id: ChatId,
        media_album_id: i64,
        target_chat_id: ChatId,
    ) -> Result<bool, DomainError>;
    /// 统计指定时间之后的转发投递结果。
    async fn delivery_stats(
        &self,
        since: time::OffsetDateTime,
    ) -> Result<ForwardStats, DomainError>;
}

/// 自动化规则仓储。
#[async_trait]
pub trait RuleRepository: Send + Sync {
    /// 列出账号下的全部规则。
    async fn list(&self, account_id: AccountId) -> Result<Vec<AutomationRule>, DomainError>;
    /// 按标识查询规则。
    async fn find(&self, id: RuleId) -> Result<Option<AutomationRule>, DomainError>;
    /// 新增或更新规则。
    async fn save(&self, rule: &AutomationRule) -> Result<(), DomainError>;
    /// 删除规则；规则执行记录保留，便于追溯。
    async fn delete(&self, id: RuleId) -> Result<bool, DomainError>;
    /// 追加一条执行记录。
    async fn append_execution(&self, execution: &RuleExecution) -> Result<(), DomainError>;
    /// 读取执行记录；`rule_id` 为空时返回全部规则最近记录。
    async fn list_executions(
        &self,
        rule_id: Option<RuleId>,
        limit: u32,
    ) -> Result<Vec<RuleExecution>, DomainError>;
}

/// 定时任务与执行记录仓储。
#[async_trait]
pub trait TaskRepository: Send + Sync {
    /// 列出全部任务。
    async fn list(&self) -> Result<Vec<ScheduledTask>, DomainError>;
    /// 按标识查询任务。
    async fn find(&self, id: TaskId) -> Result<Option<ScheduledTask>, DomainError>;
    /// 新增或更新任务。
    async fn save(&self, task: &ScheduledTask) -> Result<(), DomainError>;
    /// 删除任务。
    async fn delete(&self, id: TaskId) -> Result<bool, DomainError>;
    /// 追加执行记录。
    async fn append_execution(&self, execution: &TaskExecution) -> Result<(), DomainError>;
    /// 读取任务的执行记录。
    async fn list_executions(
        &self,
        task_id: TaskId,
        limit: u32,
    ) -> Result<Vec<TaskExecution>, DomainError>;
}

/// 应用配置仓储（键值对）。
#[async_trait]
pub trait SettingsRepository: Send + Sync {
    /// 读取配置项。
    async fn get(&self, key: &str) -> Result<Option<String>, DomainError>;
    /// 写入配置项。
    async fn put(&self, key: &str, value: &str) -> Result<(), DomainError>;
    /// 读取全部配置项。
    async fn all(&self) -> Result<Vec<(String, String)>, DomainError>;
}

/// 系统事件仓储，用于事件监控与历史回放。
#[async_trait]
pub trait EventRepository: Send + Sync {
    /// 持久化事件。
    async fn append(&self, event: &EventEnvelope) -> Result<(), DomainError>;
    /// 读取最近的事件。
    async fn list(&self, limit: u32) -> Result<Vec<EventEnvelope>, DomainError>;
    /// 按条件查询事件。
    async fn query(&self, filter: &EventFilter) -> Result<Vec<EventEnvelope>, DomainError>;
    /// 按条件统计事件数量。
    async fn count(&self, filter: &EventFilter) -> Result<u64, DomainError>;
    /// 删除指定时间之前的事件，返回删除数量。
    async fn prune(&self, before: time::OffsetDateTime) -> Result<u64, DomainError>;
}
