//! 自动化规则领域模型：触发器 → 条件 → 动作。
//!
//! 规则归属账号：动作里的会话 ID 只有在该账号的上下文里才有意义，同时避免
//! 多账号下「用哪个账号发送」的歧义。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{AccountId, ChatId, ExecutionStatus, MessageId, MessageKind, RuleId, UserId};

/// 一条自动化规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRule {
    /// 规则标识。
    pub id: RuleId,
    /// 规则所属账号。
    pub account_id: AccountId,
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
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Trigger {
    /// 收到消息；`chat_ids` 为空表示任意会话。
    MessageReceived {
        /// 关注的会话。
        chat_ids: Vec<ChatId>,
    },
    /// 周期性触发，由调度器负责计时（阶段 5 的调度器接入后生效）。
    Timer {
        /// 间隔秒数。
        interval_seconds: u64,
    },
}

/// 规则条件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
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
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    /// 转发到指定会话（原生转发，保留来源）。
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
///
/// 每条记录对应「一条消息命中一条规则」；同一规则命中多条消息会产生多条记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleExecution {
    /// 记录标识。
    pub id: Uuid,
    /// 规则标识。
    pub rule_id: RuleId,
    /// 规则名称（冗余保存，便于历史追溯）。
    pub rule_name: String,
    /// 规则所属账号。
    pub account_id: AccountId,
    /// 触发消息所在会话。
    pub chat_id: ChatId,
    /// 触发消息标识。
    pub message_id: MessageId,
    /// 执行状态。
    pub status: ExecutionStatus,
    /// 动作摘要，例如「转发 → #-100123」。
    pub detail: String,
    /// 失败原因；成功时为空。
    pub error: Option<String>,
    /// 触发时间。
    #[serde(with = "crate::timestamp")]
    pub triggered_at: OffsetDateTime,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_trigger_and_action_fields_as_camel_case() {
        let trigger = Trigger::Timer {
            interval_seconds: 60,
        };
        let action = Action::SendText {
            chat_id: ChatId(-100),
            text: "hello".to_owned(),
        };

        let trigger_json = serde_json::to_value(&trigger).expect("触发器应可序列化");
        let action_json = serde_json::to_value(&action).expect("动作应可序列化");

        assert_eq!(trigger_json["kind"], "timer");
        assert_eq!(trigger_json["intervalSeconds"], 60);
        assert_eq!(action_json["kind"], "send_text");
        assert_eq!(action_json["chatId"], -100);
    }
}
