//! 账号相关命令。

use serde::Serialize;
use tauri::State;
use teledesk_app_core::App;
use teledesk_application::LoginCode;
use teledesk_domain::{Account, AccountId, AccountStatus};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 登录态快照，供登录对话框轮询。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStateView {
    /// 规范化后的手机号。
    pub phone: String,
    /// 展示名称。
    pub display_name: String,
    /// 账号状态。
    pub status: AccountStatus,
    /// 是否已授权。
    pub authorized: bool,
    /// 验证码投递信息。
    pub code: Option<LoginCodeView>,
    /// 最近一次登录失败原因。
    pub error: Option<String>,
    /// 限流解除时间（Unix 毫秒），前端据此倒计时。
    pub retry_at: Option<i64>,
}

/// 验证码投递信息。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginCodeView {
    /// 本次投递方式。
    pub label: String,
    /// 重发时会改用的方式。
    pub next_label: Option<String>,
    /// 距下一次允许重发的秒数。
    pub timeout_seconds: i64,
    /// 验证码位数。
    pub length: Option<i32>,
    /// 发送时间（Unix 毫秒），前端据此算倒计时。
    pub sent_at: i64,
}

impl From<LoginCode> for LoginCodeView {
    fn from(code: LoginCode) -> Self {
        Self {
            label: code.label,
            next_label: code.next_label,
            timeout_seconds: code.timeout_seconds,
            length: code.length,
            sent_at: (code.sent_at.unix_timestamp_nanos() / 1_000_000) as i64,
        }
    }
}

/// 读取登录态快照。
#[tauri::command]
pub async fn account_login_state(
    app: State<'_, App>,
    account_id: String,
) -> Result<LoginStateView, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    let state = app.context().sessions.login_state(account_id).await?;
    Ok(LoginStateView {
        phone: state.phone,
        display_name: state.display_name,
        status: state.status,
        authorized: state.authorized,
        code: state.code.map(Into::into),
        error: state.error,
        retry_at: state
            .retry_at
            .map(|value| (value.unix_timestamp_nanos() / 1_000_000) as i64),
    })
}

/// 重新发送登录验证码。
#[tauri::command]
pub async fn account_resend_code(
    app: State<'_, App>,
    account_id: String,
) -> Result<(), CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    app.context().sessions.resend_code(account_id).await?;
    Ok(())
}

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

/// 删除账号及其本地 TDLib 数据，返回是否确实删除。
#[tauri::command]
pub async fn account_delete(app: State<'_, App>, account_id: String) -> Result<bool, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app.context().sessions.forget(account_id).await?)
}
