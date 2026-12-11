//! 会话仓储实现。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{AccountId, Chat, ChatId, ChatKind, ChatRepository, DomainError};

use crate::convert::{from_bool, from_millis, storage_error, to_bool, to_millis, uuid_from_str};

const SELECT_BY_ACCOUNT: &str = "SELECT account_id, chat_id, kind, raw_kind, title, username, \
     unread_count, pinned, archived, description, member_count, updated_at FROM chats \
     WHERE account_id = ? ORDER BY pinned DESC, updated_at DESC";
const SELECT_ONE: &str = "SELECT account_id, chat_id, kind, raw_kind, title, username, unread_count, \
     pinned, archived, description, member_count, updated_at FROM chats \
     WHERE account_id = ? AND chat_id = ?";
const UPSERT: &str = "INSERT INTO chats (account_id, chat_id, kind, raw_kind, title, username, \
     unread_count, pinned, archived, description, member_count, updated_at) \
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT(account_id, chat_id) DO UPDATE SET kind = excluded.kind, \
     raw_kind = excluded.raw_kind, title = excluded.title, username = excluded.username, \
     unread_count = excluded.unread_count, pinned = excluded.pinned, \
     archived = excluded.archived, description = excluded.description, \
     member_count = excluded.member_count, updated_at = excluded.updated_at";

/// SQLite 会话仓储。
#[derive(Debug, Clone)]
pub struct SqliteChatRepository {
    pool: SqlitePool,
}

impl SqliteChatRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ChatRow {
    account_id: String,
    chat_id: i64,
    kind: String,
    raw_kind: String,
    title: String,
    username: Option<String>,
    unread_count: i64,
    pinned: i64,
    archived: i64,
    description: Option<String>,
    member_count: Option<i64>,
    updated_at: i64,
}

impl TryFrom<ChatRow> for Chat {
    type Error = DomainError;

    fn try_from(row: ChatRow) -> Result<Self, Self::Error> {
        let unread_count = u32::try_from(row.unread_count)
            .map_err(|error| DomainError::Storage(format!("非法未读数: {error}")))?;
        let member_count = row
            .member_count
            .map(|count| {
                u32::try_from(count)
                    .map_err(|error| DomainError::Storage(format!("非法成员数: {error}")))
            })
            .transpose()?;
        Ok(Self {
            id: ChatId(row.chat_id),
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            kind: chat_kind_from_str(&row.kind)?,
            raw_kind: row.raw_kind,
            title: row.title,
            username: row.username,
            unread_count,
            pinned: from_bool(row.pinned),
            archived: from_bool(row.archived),
            description: row.description,
            member_count,
            updated_at: from_millis(row.updated_at)?,
        })
    }
}

#[async_trait]
impl ChatRepository for SqliteChatRepository {
    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Chat>, DomainError> {
        let rows = sqlx::query_as::<_, ChatRow>(SELECT_BY_ACCOUNT)
            .bind(account_id.0.to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Chat::try_from).collect()
    }

    async fn find(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
    ) -> Result<Option<Chat>, DomainError> {
        let row = sqlx::query_as::<_, ChatRow>(SELECT_ONE)
            .bind(account_id.0.to_string())
            .bind(chat_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(Chat::try_from).transpose()
    }

    async fn upsert(&self, chat: &Chat) -> Result<(), DomainError> {
        sqlx::query(UPSERT)
            .bind(chat.account_id.0.to_string())
            .bind(chat.id.0)
            .bind(chat_kind_to_str(chat.kind))
            .bind(&chat.raw_kind)
            .bind(&chat.title)
            .bind(&chat.username)
            .bind(i64::from(chat.unread_count))
            .bind(to_bool(chat.pinned))
            .bind(to_bool(chat.archived))
            .bind(&chat.description)
            .bind(chat.member_count.map(i64::from))
            .bind(to_millis(chat.updated_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }
}

fn chat_kind_to_str(kind: ChatKind) -> &'static str {
    match kind {
        ChatKind::Private => "private",
        ChatKind::Group => "group",
        ChatKind::Supergroup => "supergroup",
        ChatKind::Channel => "channel",
        ChatKind::Bot => "bot",
        ChatKind::Unknown => "unknown",
    }
}

fn chat_kind_from_str(value: &str) -> Result<ChatKind, DomainError> {
    match value {
        "private" => Ok(ChatKind::Private),
        "group" => Ok(ChatKind::Group),
        "supergroup" => Ok(ChatKind::Supergroup),
        "channel" => Ok(ChatKind::Channel),
        "bot" => Ok(ChatKind::Bot),
        "unknown" => Ok(ChatKind::Unknown),
        other => Err(DomainError::Storage(format!("未知会话类型: {other}"))),
    }
}
