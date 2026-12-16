//! 消息仓储实现。只保存索引和必要元数据，不复制全部历史消息。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{
    AccountId, ChatId, DomainError, Message, MessageEntity, MessageId, MessageKind, MessageMedia,
    MessageRepository, UserId,
};
use time::OffsetDateTime;

use crate::convert::{from_json, from_millis, storage_error, to_json, to_millis, uuid_from_str};

const SELECT_BY_CHAT: &str = "SELECT account_id, chat_id, message_id, sender_id, kind, text, \
     entities, media, media_album_id, sent_at FROM messages WHERE account_id = ? AND chat_id = ? \
     ORDER BY sent_at DESC LIMIT ?";
const SELECT_ONE: &str = "SELECT account_id, chat_id, message_id, sender_id, kind, text, entities, \
     media, media_album_id, sent_at FROM messages WHERE account_id = ? AND chat_id = ? \
     AND message_id = ?";
const SEARCH: &str = "SELECT account_id, chat_id, message_id, sender_id, kind, text, entities, \
     media, media_album_id, sent_at FROM messages WHERE account_id = ? AND chat_id = ? \
     AND text LIKE '%' || ? || '%' ORDER BY sent_at DESC LIMIT ?";
const SEARCH_ACCOUNT: &str = "SELECT account_id, chat_id, message_id, sender_id, kind, text, \
     entities, media, media_album_id, sent_at FROM messages WHERE account_id = ? \
     AND text LIKE '%' || ? || '%' ORDER BY sent_at DESC LIMIT ?";
const UPSERT: &str = "INSERT INTO messages (account_id, chat_id, message_id, sender_id, kind, text, \
     entities, media, media_album_id, sent_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT(account_id, chat_id, message_id) \
     DO UPDATE SET sender_id = excluded.sender_id, kind = excluded.kind, text = excluded.text, \
     entities = excluded.entities, media = excluded.media, \
     media_album_id = excluded.media_album_id, sent_at = excluded.sent_at";

/// SQLite 消息仓储。
#[derive(Debug, Clone)]
pub struct SqliteMessageRepository {
    pool: SqlitePool,
}

impl SqliteMessageRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct MessageRow {
    account_id: String,
    chat_id: i64,
    message_id: i64,
    sender_id: Option<i64>,
    kind: String,
    text: Option<String>,
    entities: Option<String>,
    media: Option<String>,
    media_album_id: i64,
    sent_at: i64,
}

impl TryFrom<MessageRow> for Message {
    type Error = DomainError;

    fn try_from(row: MessageRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: MessageId(row.message_id),
            chat_id: ChatId(row.chat_id),
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            sender_id: row.sender_id.map(UserId),
            kind: message_kind_from_str(&row.kind)?,
            text: row.text,
            entities: row
                .entities
                .as_deref()
                .map(from_json::<Vec<MessageEntity>>)
                .transpose()?
                .unwrap_or_default(),
            media: row
                .media
                .as_deref()
                .map(from_json::<MessageMedia>)
                .transpose()?,
            media_album_id: row.media_album_id,
            sent_at: from_millis(row.sent_at)?,
        })
    }
}

#[async_trait]
impl MessageRepository for SqliteMessageRepository {
    async fn append(&self, message: &Message) -> Result<(), DomainError> {
        sqlx::query(UPSERT)
            .bind(message.account_id.0.to_string())
            .bind(message.chat_id.0)
            .bind(message.id.0)
            .bind(message.sender_id.map(|sender_id| sender_id.0))
            .bind(message_kind_to_str(message.kind))
            .bind(&message.text)
            .bind(to_json(&message.entities)?)
            .bind(message.media.as_ref().map(to_json).transpose()?)
            .bind(message.media_album_id)
            .bind(to_millis(message.sent_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn find(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        message_id: MessageId,
    ) -> Result<Option<Message>, DomainError> {
        let row = sqlx::query_as::<_, MessageRow>(SELECT_ONE)
            .bind(account_id.0.to_string())
            .bind(chat_id.0)
            .bind(message_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(Message::try_from).transpose()
    }

    async fn list_by_chat(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError> {
        let rows = sqlx::query_as::<_, MessageRow>(SELECT_BY_CHAT)
            .bind(account_id.0.to_string())
            .bind(chat_id.0)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Message::try_from).collect()
    }

    async fn search(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError> {
        let rows = sqlx::query_as::<_, MessageRow>(SEARCH)
            .bind(account_id.0.to_string())
            .bind(chat_id.0)
            .bind(keyword)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Message::try_from).collect()
    }

    async fn search_account(
        &self,
        account_id: AccountId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, DomainError> {
        let rows = sqlx::query_as::<_, MessageRow>(SEARCH_ACCOUNT)
            .bind(account_id.0.to_string())
            .bind(keyword)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Message::try_from).collect()
    }

    async fn count_since(&self, since: OffsetDateTime) -> Result<u64, DomainError> {
        let count =
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM messages WHERE sent_at >= ?")
                .bind(to_millis(since))
                .fetch_one(&self.pool)
                .await
                .map_err(storage_error)?;
        u64::try_from(count)
            .map_err(|error| DomainError::Storage(format!("非法消息计数 {count}: {error}")))
    }
}

fn message_kind_to_str(kind: MessageKind) -> &'static str {
    match kind {
        MessageKind::Text => "text",
        MessageKind::Photo => "photo",
        MessageKind::Video => "video",
        MessageKind::File => "file",
        MessageKind::Audio => "audio",
        MessageKind::Voice => "voice",
        MessageKind::VideoNote => "video_note",
        MessageKind::Animation => "animation",
        MessageKind::Sticker => "sticker",
        MessageKind::Contact => "contact",
        MessageKind::Location => "location",
        MessageKind::Poll => "poll",
        MessageKind::Service => "service",
        MessageKind::Other => "other",
    }
}

fn message_kind_from_str(value: &str) -> Result<MessageKind, DomainError> {
    match value {
        "text" => Ok(MessageKind::Text),
        "photo" => Ok(MessageKind::Photo),
        "video" => Ok(MessageKind::Video),
        "file" => Ok(MessageKind::File),
        "audio" => Ok(MessageKind::Audio),
        "voice" => Ok(MessageKind::Voice),
        "video_note" => Ok(MessageKind::VideoNote),
        "animation" => Ok(MessageKind::Animation),
        "sticker" => Ok(MessageKind::Sticker),
        "contact" => Ok(MessageKind::Contact),
        "location" => Ok(MessageKind::Location),
        "poll" => Ok(MessageKind::Poll),
        "service" => Ok(MessageKind::Service),
        "other" => Ok(MessageKind::Other),
        other => Err(DomainError::Storage(format!("未知消息类型: {other}"))),
    }
}
