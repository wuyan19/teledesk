//! 账号相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{Account, AccountId};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出全部账号。
#[tauri::command]
pub async fn list_accounts(app: State<'_, App>) -> Result<Vec<Account>, CommandError> {
    Ok(app.context().services.accounts.list().await?)
}

/// 读取单个账号。
#[tauri::command]
pub async fn get_account(app: State<'_, App>, account_id: String) -> Result<Account, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app.context().services.accounts.get(account_id).await?)
}
