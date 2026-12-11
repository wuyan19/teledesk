//! 联系人相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{AccountId, Contact, UserId};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出本地联系人。
#[tauri::command]
pub async fn list_contacts(
    app: State<'_, App>,
    account_id: String,
) -> Result<Vec<Contact>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app.context().services.contacts.list(account_id).await?)
}

/// 从 Telegram 同步联系人。
#[tauri::command]
pub async fn contact_sync(
    app: State<'_, App>,
    account_id: String,
    limit: Option<u32>,
) -> Result<Vec<Contact>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .contacts
        .sync(account_id, limit.unwrap_or(200))
        .await?)
}

/// 在本地联系人中搜索。
#[tauri::command]
pub async fn contact_search(
    app: State<'_, App>,
    account_id: String,
    keyword: String,
) -> Result<Vec<Contact>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .contacts
        .search(account_id, &keyword)
        .await?)
}

/// 更新联系人的本地备注与标签。
#[tauri::command]
pub async fn contact_update(
    app: State<'_, App>,
    account_id: String,
    user_id: i64,
    note: Option<String>,
    tags: Vec<String>,
) -> Result<Contact, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .contacts
        .update_local(account_id, UserId(user_id), note, tags)
        .await?)
}

/// 删除本地联系人记录。
#[tauri::command]
pub async fn contact_delete(
    app: State<'_, App>,
    account_id: String,
    user_id: i64,
) -> Result<bool, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .contacts
        .remove(account_id, UserId(user_id))
        .await?)
}
