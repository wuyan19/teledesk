//! 定时任务相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::ScheduledTask;

use crate::commands::CommandError;

/// 列出全部定时任务。
#[tauri::command]
pub async fn list_tasks(app: State<'_, App>) -> Result<Vec<ScheduledTask>, CommandError> {
    Ok(app.context().services.tasks.list().await?)
}
