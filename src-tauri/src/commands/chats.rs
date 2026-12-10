//! 会话与消息相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{AccountId, Chat, ChatId, Message};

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
