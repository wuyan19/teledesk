//! 消息转发领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{AccountId, ChatId, MappingId, MessageId, MessageKind, UserId};

/// 转发映射：一个源会话到一组目标会话。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardMapping {
    /// 映射标识。
    pub id: MappingId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 目标会话，一个映射可以有多个目标。
    pub target_chat_ids: Vec<ChatId>,
    /// 启停状态。
    pub status: MappingStatus,
    /// 转发策略。
    pub strategy: ForwardStrategy,
    /// 过滤条件。
    pub filters: ForwardFilters,
    /// 创建时间。
    #[serde(with = "crate::timestamp")]
    pub created_at: OffsetDateTime,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 映射启停状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingStatus {
    /// 启用。
    #[default]
    Enabled,
    /// 暂停。
    Paused,
}

/// 转发策略。
///
/// 原生转发和复制内容后重新发送是不同操作，必须保留 Telegram 消息属性与来源
/// 信息（架构 10.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardStrategy {
    /// 原生转发，保留来源信息。
    #[default]
    Native,
    /// 复制内容后重新发送。
    Copy,
}

/// 消息过滤条件；空集合表示该维度不限制。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForwardFilters {
    /// 允许的消息类型。
    pub message_kinds: Vec<MessageKind>,
    /// 关键词，命中任意一个即通过；大小写不敏感。
    pub keywords: Vec<String>,
    /// 排除的发送者。
    pub excluded_sender_ids: Vec<UserId>,
    /// 仅允许的发送者。
    pub included_sender_ids: Vec<UserId>,
    /// 文本替换规则，仅对 `Copy` 策略的纯文本消息生效。
    pub replacements: Vec<ForwardReplacement>,
}

/// 复制转发时的文本替换规则。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardReplacement {
    /// 被替换的文本。
    pub from: String,
    /// 替换后的文本。
    pub to: String,
}

impl ForwardFilters {
    /// 按顺序应用文本替换；没有命中时原样返回。
    #[must_use]
    pub fn apply_replacements(&self, text: &str) -> String {
        let mut result = text.to_owned();
        for replacement in &self.replacements {
            if replacement.from.is_empty() {
                continue;
            }
            result = result.replace(&replacement.from, &replacement.to);
        }
        result
    }
}

/// 一次转发尝试的记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardLog {
    /// 记录标识。
    pub id: Uuid,
    /// 所属映射。
    pub mapping_id: MappingId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 源消息；相册取组内最小消息 ID 作为代表。
    pub message_id: MessageId,
    /// 相册（媒体组）标识；0 表示单条消息。
    #[serde(default)]
    pub media_album_id: i64,
    /// 目标会话。
    pub target_chat_id: ChatId,
    /// 执行结果。
    pub status: ForwardStatus,
    /// 第几次尝试，从 1 开始。
    pub attempt: u32,
    /// 失败原因。
    pub error: Option<String>,
    /// 尝试时间。
    #[serde(with = "crate::timestamp")]
    pub attempted_at: OffsetDateTime,
}

/// 转发执行结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardStatus {
    /// 成功。
    Succeeded,
    /// 失败。
    Failed,
    /// 被规则跳过。
    Skipped,
    /// 判定为重复消息。
    Duplicate,
}

/// Telegram Adapter 的转发请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardRequest {
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 待转发的消息。
    pub message_ids: Vec<MessageId>,
    /// 目标会话。
    pub target_chat_ids: Vec<ChatId>,
    /// 转发策略。
    pub strategy: ForwardStrategy,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_legacy_filters_without_replacements() {
        let filters: ForwardFilters = serde_json::from_str(
            r#"{"messageKinds":["text"],"keywords":["促销"],"excludedSenderIds":[],"includedSenderIds":[]}"#,
        )
        .expect("旧配置应可反序列化");

        assert_eq!(filters.message_kinds, vec![MessageKind::Text]);
        assert!(filters.replacements.is_empty());
    }

    #[test]
    fn applies_replacements_in_order() {
        let filters = ForwardFilters {
            replacements: vec![
                ForwardReplacement {
                    from: "广告".to_owned(),
                    to: "推广".to_owned(),
                },
                ForwardReplacement {
                    from: "推广".to_owned(),
                    to: "活动".to_owned(),
                },
            ],
            ..ForwardFilters::default()
        };

        assert_eq!(filters.apply_replacements("这是广告"), "这是活动");
        assert_eq!(filters.apply_replacements("无关内容"), "无关内容");
    }
}
