//! 自动化规则领域模型：触发器 → 条件 → 动作。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{ChatId, MessageKind, RuleId, UserId};

/// 一条自动化规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRule {
    /// 规则标识。
    pub id: RuleId,
    /// 规则名称。
    pub name: String,
    /// 是否启用。
    pub enabled: bool,
    /// 触发器。
    pub trigger: Trigger,
    /// 条件，全部满足才执行动作。
    pub conditions: Vec<Condition>,
    /// 命中后执行的动作。
    pub actions: Vec<Action>,
    /// 创建时间。
    #[serde(with = "crate::timestamp")]
    pub created_at: OffsetDateTime,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 规则触发器。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    /// 收到消息；`chat_ids` 为空表示任意会话。
    MessageReceived {
        /// 关注的会话。
        chat_ids: Vec<ChatId>,
    },
    /// 周期性触发，由调度器负责计时（阶段 5）。
    Timer {
        /// 间隔秒数。
        interval_seconds: u64,
    },
}

/// 规则条件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Condition {
    /// 文本包含任意关键词。
    KeywordAny {
        /// 关键词列表。
        keywords: Vec<String>,
    },
    /// 文本包含全部关键词。
    KeywordAll {
        /// 关键词列表。
        keywords: Vec<String>,
    },
    /// 消息类型属于给定集合。
    MessageKindIn {
        /// 允许的类型。
        kinds: Vec<MessageKind>,
    },
    /// 会话属于给定集合。
    ChatIn {
        /// 会话列表。
        chat_ids: Vec<ChatId>,
    },
    /// 发送者属于给定集合。
    SenderIn {
        /// 用户列表。
        user_ids: Vec<UserId>,
    },
    /// 取反。
    Not {
        /// 子条件。
        condition: Box<Condition>,
    },
    /// 全部满足。
    All {
        /// 子条件。
        conditions: Vec<Condition>,
    },
    /// 任意满足。
    Any {
        /// 子条件。
        conditions: Vec<Condition>,
    },
}

/// 规则动作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// 转发到指定会话。
    ForwardTo {
        /// 目标会话。
        chat_ids: Vec<ChatId>,
    },
    /// 发送固定文本。
    SendText {
        /// 目标会话。
        chat_id: ChatId,
        /// 文本内容。
        text: String,
    },
}

/// 一次规则执行记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleExecution {
    /// 记录标识。
    pub id: Uuid,
    /// 规则标识。
    pub rule_id: RuleId,
    /// 规则名称（冗余保存，便于历史追溯）。
    pub rule_name: String,
    /// 是否命中。
    pub matched: bool,
    /// 触发时间。
    #[serde(with = "crate::timestamp")]
    pub triggered_at: OffsetDateTime,
}
