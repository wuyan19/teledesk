//! 领域事件与前后端统一事件结构（架构 7.2）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AccountId, AccountStatus, ChatId, DomainError, MappingId, Message, MessageId, RuleId, TaskId,
};

/// 事件负载的 schema 版本。负载结构不兼容变更时必须递增。
pub const EVENT_SCHEMA_VERSION: u32 = 1;

/// 事件统一结构，前端通过 Tauri Event 收到同一形状的数据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    /// 事件唯一标识。
    pub event_id: Uuid,
    /// 事件类型，例如 `message.new`。
    pub event_type: String,
    /// 负载 schema 版本。
    pub version: u32,
    /// 事件发生时间。
    #[serde(with = "crate::timestamp")]
    pub timestamp: OffsetDateTime,
    /// 相关账号；系统级事件为空。
    pub account_id: Option<AccountId>,
    /// 事件负载。
    pub payload: Value,
}

impl EventEnvelope {
    /// 由领域事件构造统一事件。
    pub fn from_event(event: DomainEvent) -> Result<Self, DomainError> {
        event.into_envelope()
    }
}

/// 内部领域事件。所有模块通过事件总线收发，不直接互相调用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DomainEvent {
    /// 账号授权状态变化。
    AccountAuthorization {
        /// 账号。
        account_id: AccountId,
        /// 新状态。
        status: AccountStatus,
    },
    /// Telegram 连接状态变化。
    TelegramConnection {
        /// 账号。
        account_id: AccountId,
        /// 是否在线。
        online: bool,
    },
    /// 收到新消息。
    NewMessage {
        /// 消息。
        message: Message,
    },
    /// 消息被编辑。
    MessageUpdated {
        /// 消息。
        message: Message,
    },
    /// 开始执行转发。
    ForwardStarted {
        /// 映射。
        mapping_id: MappingId,
        /// 源会话。
        source_chat_id: ChatId,
    },
    /// 转发完成。
    ForwardCompleted {
        /// 映射。
        mapping_id: MappingId,
        /// 源消息。
        message_id: MessageId,
        /// 目标会话。
        target_chat_id: ChatId,
    },
    /// 转发失败。
    ForwardFailed {
        /// 映射。
        mapping_id: MappingId,
        /// 源消息。
        message_id: MessageId,
        /// 目标会话。
        target_chat_id: ChatId,
        /// 失败原因。
        reason: String,
    },
    /// 自动化规则被触发并开始执行动作。
    AutomationTriggered {
        /// 规则所属账号。
        account_id: AccountId,
        /// 规则。
        rule_id: RuleId,
        /// 规则名称。
        rule_name: String,
    },
    /// 自动化规则动作执行失败。
    AutomationFailed {
        /// 规则所属账号。
        account_id: AccountId,
        /// 规则。
        rule_id: RuleId,
        /// 规则名称。
        rule_name: String,
        /// 失败原因。
        reason: String,
    },
    /// 定时任务执行失败。
    TaskFailed {
        /// 任务。
        task_id: TaskId,
        /// 任务名称。
        task_name: String,
        /// 失败原因。
        reason: String,
    },
    /// 系统错误。
    SystemError {
        /// 出错模块。
        source: String,
        /// 错误信息。
        message: String,
    },
    /// 系统运行状态。
    SystemStatus {
        /// 是否就绪。
        ready: bool,
    },
}

impl DomainEvent {
    /// 事件类型字符串，与架构 7.2 的事件命名一致。
    #[must_use]
    pub fn event_type(&self) -> &'static str {
        match self {
            Self::AccountAuthorization { .. } => "account.authorization",
            Self::TelegramConnection { .. } => "telegram.connection",
            Self::NewMessage { .. } => "message.new",
            Self::MessageUpdated { .. } => "message.updated",
            Self::ForwardStarted { .. } => "forward.started",
            Self::ForwardCompleted { .. } => "forward.completed",
            Self::ForwardFailed { .. } => "forward.failed",
            Self::AutomationTriggered { .. } => "automation.triggered",
            Self::AutomationFailed { .. } => "automation.failed",
            Self::TaskFailed { .. } => "task.failed",
            Self::SystemError { .. } => "system.error",
            Self::SystemStatus { .. } => "system.status",
        }
    }

    /// 事件所属账号。
    #[must_use]
    pub fn account_id(&self) -> Option<AccountId> {
        match self {
            Self::AccountAuthorization { account_id, .. }
            | Self::TelegramConnection { account_id, .. }
            | Self::AutomationTriggered { account_id, .. }
            | Self::AutomationFailed { account_id, .. } => Some(*account_id),
            Self::NewMessage { message } | Self::MessageUpdated { message } => {
                Some(message.account_id)
            }
            Self::ForwardStarted { .. }
            | Self::ForwardCompleted { .. }
            | Self::ForwardFailed { .. }
            | Self::TaskFailed { .. }
            | Self::SystemError { .. }
            | Self::SystemStatus { .. } => None,
        }
    }

    /// 转换为统一事件结构。
    pub fn into_envelope(self) -> Result<EventEnvelope, DomainError> {
        let event_type = self.event_type().to_owned();
        let account_id = self.account_id();
        let payload = serde_json::to_value(&self)
            .map_err(|error| DomainError::Serialization(error.to_string()))?;
        Ok(EventEnvelope {
            event_id: Uuid::new_v4(),
            event_type,
            version: EVENT_SCHEMA_VERSION,
            timestamp: OffsetDateTime::now_utc(),
            account_id,
            payload,
        })
    }
}
