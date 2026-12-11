//! 消息文本实体。
//!
//! TDLib 的 `formattedText` 由纯文本和实体区间组成；实体偏移以 UTF-16 代码单元
//! 计数。这里只保留渲染、替换与编辑需要的类型，不把 TDLib 原始 JSON 暴露给业务层。

use serde::{Deserialize, Serialize};

/// 一段带类型的文本区间。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageEntity {
    /// 起始偏移（UTF-16 代码单元）。
    pub offset: u32,
    /// 长度（UTF-16 代码单元）。
    pub length: u32,
    /// 实体类型。
    #[serde(flatten)]
    pub kind: MessageEntityKind,
}

/// 实体类型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessageEntityKind {
    /// 裸 URL，文本本身就是地址。
    Url,
    /// 文本链接：显示文字与目标地址分离。
    TextUrl {
        /// 目标地址。
        url: String,
    },
    /// 电话号码。
    PhoneNumber,
    /// 用户名提及。
    Mention,
    /// 话题标签。
    Hashtag,
    /// 机器人命令。
    BotCommand,
    /// 加粗。
    Bold,
    /// 斜体。
    Italic,
    /// 下划线。
    Underline,
    /// 删除线。
    Strikethrough,
    /// 剧透。
    Spoiler,
    /// 行内代码。
    Code,
    /// 代码块。
    Pre {
        /// 语言，可能为空。
        language: Option<String>,
    },
    /// 引用块。
    Blockquote,
    /// 按用户 ID 的提及。
    TextMention {
        /// Telegram 用户标识。
        user_id: i64,
    },
    /// 自定义 emoji。
    CustomEmoji {
        /// 自定义 emoji 标识。
        custom_emoji_id: i64,
    },
    /// 本版本未识别的实体；编辑时丢弃。
    Unknown,
}

impl MessageEntity {
    /// 结束偏移（UTF-16 代码单元）。
    #[must_use]
    pub fn end(&self) -> u32 {
        self.offset.saturating_add(self.length)
    }

    /// 是否为可点击链接。
    #[must_use]
    pub fn is_link(&self) -> bool {
        matches!(
            self.kind,
            MessageEntityKind::Url | MessageEntityKind::TextUrl { .. }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_text_url_entity() {
        let entity = MessageEntity {
            offset: 2,
            length: 4,
            kind: MessageEntityKind::TextUrl {
                url: "https://t.me/example?start=A000001".to_owned(),
            },
        };

        let json = serde_json::to_string(&entity).expect("实体应可序列化");
        let decoded: MessageEntity = serde_json::from_str(&json).expect("实体应可反序列化");

        assert_eq!(decoded, entity);
        assert!(decoded.is_link());
    }
}
