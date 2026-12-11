//! 会话（私聊、群组、频道、机器人）领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{AccountId, ChatId};

/// 统一抽象后的 Telegram 会话。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    /// Telegram 会话标识。
    pub id: ChatId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 内部统一分类。
    pub kind: ChatKind,
    /// TDLib 原始类型名，保留原始语义以便后续扩展。
    pub raw_kind: String,
    /// 会话标题。
    pub title: String,
    /// 公开用户名。
    pub username: Option<String>,
    /// 未读消息数。
    pub unread_count: u32,
    /// 是否置顶。
    pub pinned: bool,
    /// 是否归档。
    pub archived: bool,
    /// 会话简介（群组、频道由 Telegram 提供；私聊为空）。
    pub description: Option<String>,
    /// 成员数（群组、超级群组、频道；私聊为空）。
    pub member_count: Option<u32>,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 会话统一分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatKind {
    /// 私聊。
    Private,
    /// 普通群组。
    Group,
    /// 超级群组。
    Supergroup,
    /// 频道。
    Channel,
    /// 机器人会话。
    Bot,
    /// 暂不支持的类型。
    Unknown,
}
