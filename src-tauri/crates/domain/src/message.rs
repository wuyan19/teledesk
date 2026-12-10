//! 消息领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{AccountId, ChatId, MessageId, UserId};

/// 消息。保留 Telegram 原始消息 ID、会话 ID、账号 ID 与类型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// Telegram 消息标识。
    pub id: MessageId,
    /// 所属会话。
    pub chat_id: ChatId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 发送者，频道消息可能为空。
    pub sender_id: Option<UserId>,
    /// 消息类型。
    pub kind: MessageKind,
    /// 文本内容；媒体消息可能为空。
    pub text: Option<String>,
    /// 发送时间。
    pub sent_at: OffsetDateTime,
}

impl Message {
    /// 构造一条消息。
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        id: MessageId,
        chat_id: ChatId,
        account_id: AccountId,
        sender_id: Option<UserId>,
        kind: MessageKind,
        text: Option<String>,
        sent_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            chat_id,
            account_id,
            sender_id,
            kind,
            text,
            sent_at,
        }
    }
}

/// 消息类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// 文本。
    Text,
    /// 图片。
    Photo,
    /// 视频。
    Video,
    /// 文件。
    File,
    /// 音频。
    Audio,
    /// 语音。
    Voice,
    /// 动画（GIF）。
    Animation,
    /// 贴纸。
    Sticker,
    /// 联系人。
    Contact,
    /// 位置。
    Location,
    /// 投票。
    Poll,
    /// 服务消息。
    Service,
    /// 暂不支持的类型。
    Other,
}
