//! 消息领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{AccountId, ChatId, MessageEntity, MessageId, UserId};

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
    /// 文本实体（链接、手机号、格式等），偏移为 UTF-16 代码单元。
    #[serde(default)]
    pub entities: Vec<MessageEntity>,
    /// 媒体元数据；纯文本消息为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MessageMedia>,
    /// 相册（媒体组）标识；0 表示不属于相册。
    #[serde(default)]
    pub media_album_id: i64,
    /// 发送时间。
    #[serde(with = "crate::timestamp")]
    pub sent_at: OffsetDateTime,
}

/// 媒体消息的展示元数据。
///
/// 只保留渲染与后续下载所需的字段，不复制 TDLib 原始结构；`file_id` 等原始
/// 标识保留下来，下载时仍由 Telegram Adapter 解析。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageMedia {
    /// TDLib 文件标识，用于按需下载。
    pub file_id: Option<i64>,
    /// 缩略图文件标识，用于图片预览。
    pub thumbnail_file_id: Option<i64>,
    /// 原始文件名。
    pub file_name: Option<String>,
    /// MIME 类型。
    pub mime_type: Option<String>,
    /// 文件大小（字节）。
    pub size: Option<u64>,
    /// 时长（秒），适用于视频、音频、语音与动画。
    pub duration_seconds: Option<u32>,
    /// 宽度（像素）。
    pub width: Option<u32>,
    /// 高度（像素）。
    pub height: Option<u32>,
    /// 音频标题。
    pub title: Option<String>,
    /// 音频表演者。
    pub performer: Option<String>,
    /// 贴纸对应的 emoji。
    pub emoji: Option<String>,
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
            entities: Vec::new(),
            media: None,
            media_album_id: 0,
            sent_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use super::*;

    #[test]
    fn serializes_timestamp_as_rfc3339() {
        let message = Message::new(
            MessageId(1),
            ChatId(-100),
            AccountId::new(),
            Some(UserId(42)),
            MessageKind::Text,
            Some("hello".to_owned()),
            OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("时间应合法"),
        );

        let json = serde_json::to_value(&message).expect("消息应可序列化");
        assert_eq!(json["sentAt"], "2023-11-14T22:13:20Z");

        let decoded: Message = serde_json::from_value(json).expect("消息应可反序列化");
        assert_eq!(decoded, message);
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
    /// 视频消息（圆形短视频）。
    VideoNote,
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
