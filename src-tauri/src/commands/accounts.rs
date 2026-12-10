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

/// 开始手机号登录，返回新创建的账号记录。
#[tauri::command]
pub async fn account_login_start(
    app: State<'_, App>,
    phone: String,
) -> Result<Account, CommandError> {
    Ok(app.context().sessions.start(&phone).await?)
}

/// 提交登录验证码。
#[tauri::command]
pub async fn account_login_code(
    app: State<'_, App>,
    account_id: String,
    code: String,
) -> Result<(), CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    app.context()
        .sessions
        .submit_code(account_id, &code)
        .await?;
    Ok(())
}

/// 提交二步验证密码。
#[tauri::command]
pub async fn account_login_password(
    app: State<'_, App>,
    account_id: String,
    password: String,
) -> Result<(), CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    app.context()
        .sessions
        .submit_password(account_id, &password)
        .await?;
    Ok(())
}

/// 退出登录。
#[tauri::command]
pub async fn account_logout(app: State<'_, App>, account_id: String) -> Result<(), CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    app.context().sessions.logout(account_id).await?;
    Ok(())
}
