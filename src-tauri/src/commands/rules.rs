//! 自动化规则相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::AutomationRule;

use crate::commands::CommandError;

/// 列出全部自动化规则。
#[tauri::command]
pub async fn list_rules(app: State<'_, App>) -> Result<Vec<AutomationRule>, CommandError> {
    Ok(app.context().services.rules.list().await?)
}
