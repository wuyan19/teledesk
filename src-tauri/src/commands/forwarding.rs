//! 转发相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{AccountId, ForwardMapping};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出账号的转发映射。
#[tauri::command]
pub async fn list_forward_mappings(
    app: State<'_, App>,
    account_id: String,
) -> Result<Vec<ForwardMapping>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .forwarding
        .list_mappings(account_id)
        .await?)
}
