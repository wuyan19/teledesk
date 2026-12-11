//! 会话与消息相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{AccountId, Chat, ChatId, Message, MessageId};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出账号的会话。
#[tauri::command]
pub async fn list_chats(
    app: State<'_, App>,
    account_id: String,
) -> Result<Vec<Chat>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app.context().services.chats.list(account_id).await?)
}

/// 读取会话内最近的消息索引。
#[tauri::command]
pub async fn list_messages(
    app: State<'_, App>,
    account_id: String,
    chat_id: i64,
    limit: Option<u32>,
) -> Result<Vec<Message>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .messages
        .list(account_id, ChatId(chat_id), limit.unwrap_or(50))
        .await?)
}

/// 读取会话详情（简介、成员数），并刷新本地缓存。
#[tauri::command]
pub async fn chat_detail(
    app: State<'_, App>,
    account_id: String,
    chat_id: i64,
) -> Result<Chat, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .chats
        .detail(account_id, ChatId(chat_id))
        .await?)
}

/// 搜索消息；`chat_id` 为空时跨会话搜索。
#[tauri::command]
pub async fn message_search(
    app: State<'_, App>,
    account_id: String,
    chat_id: Option<i64>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<Message>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    let limit = limit.unwrap_or(30);
    Ok(match chat_id {
        Some(chat_id) => {
            app.context()
                .services
                .messages
                .search(account_id, ChatId(chat_id), &query, limit)
                .await?
        }
        None => {
            app.context()
                .services
                .messages
                .search_all(account_id, &query, limit)
                .await?
        }
    })
}

/// 下载媒体缩略图并返回 data URL。
#[tauri::command]
pub async fn media_thumbnail(
    app: State<'_, App>,
    account_id: String,
    file_id: i64,
) -> Result<String, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .messages
        .thumbnail(account_id, file_id)
        .await?)
}

/// 从 Telegram 同步会话列表。
#[tauri::command]
pub async fn chat_sync(
    app: State<'_, App>,
    account_id: String,
    limit: Option<u32>,
) -> Result<Vec<Chat>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .sessions
        .sync_chats(account_id, limit.unwrap_or(50))
        .await?)
}

/// 从 Telegram 拉取会话历史并写入本地索引。
#[tauri::command]
pub async fn message_sync(
    app: State<'_, App>,
    account_id: String,
    chat_id: i64,
    limit: Option<u32>,
    from_message_id: Option<i64>,
) -> Result<Vec<Message>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .sessions
        .sync_history(
            account_id,
            ChatId(chat_id),
            limit.unwrap_or(50),
            from_message_id.map(MessageId),
        )
        .await?)
}

/// 发送文本消息并返回已入库的消息。
#[tauri::command]
pub async fn message_send(
    app: State<'_, App>,
    account_id: String,
    chat_id: i64,
    text: String,
) -> Result<Message, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .sessions
        .send_text(account_id, ChatId(chat_id), &text)
        .await?)
}
