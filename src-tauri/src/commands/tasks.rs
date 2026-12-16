//! 定时任务相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{
    RuleId, ScheduledTask, TaskExecution, TaskId, TaskOverview, TaskSchedule, TaskStatus,
};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出全部定时任务。
#[tauri::command]
pub async fn list_tasks(app: State<'_, App>) -> Result<Vec<ScheduledTask>, CommandError> {
    Ok(app.context().services.tasks.list().await?)
}

/// 列出任务视图（附带账号、规则名称与托管标记）。
#[tauri::command]
pub async fn list_task_overview(app: State<'_, App>) -> Result<Vec<TaskOverview>, CommandError> {
    Ok(app.context().services.tasks.overview().await?)
}

/// 为自动化规则创建定时任务。
#[tauri::command]
pub async fn task_create(
    app: State<'_, App>,
    rule_id: String,
    name: String,
    schedule: TaskSchedule,
) -> Result<ScheduledTask, CommandError> {
    let rule_id = RuleId(parse_uuid(&rule_id, "ruleId")?);
    Ok(app
        .context()
        .services
        .tasks
        .create(rule_id, name, schedule)
        .await?)
}

/// 更新手动任务的名称与调度时间。
#[tauri::command]
pub async fn task_update(
    app: State<'_, App>,
    task_id: String,
    name: String,
    schedule: TaskSchedule,
) -> Result<ScheduledTask, CommandError> {
    let task_id = TaskId(parse_uuid(&task_id, "taskId")?);
    Ok(app
        .context()
        .services
        .tasks
        .update(task_id, name, schedule)
        .await?)
}

/// 启用或暂停手动任务。
#[tauri::command]
pub async fn task_set_status(
    app: State<'_, App>,
    task_id: String,
    status: TaskStatus,
) -> Result<ScheduledTask, CommandError> {
    let task_id = TaskId(parse_uuid(&task_id, "taskId")?);
    Ok(app
        .context()
        .services
        .tasks
        .set_status(task_id, status)
        .await?)
}

/// 删除手动任务。
#[tauri::command]
pub async fn task_delete(app: State<'_, App>, task_id: String) -> Result<bool, CommandError> {
    let task_id = TaskId(parse_uuid(&task_id, "taskId")?);
    Ok(app.context().services.tasks.delete(task_id).await?)
}

/// 立即执行一次任务。
#[tauri::command]
pub async fn task_run_now(app: State<'_, App>, task_id: String) -> Result<(), CommandError> {
    let task_id = TaskId(parse_uuid(&task_id, "taskId")?);
    Ok(app.context().services.tasks.run_now(task_id).await?)
}

/// 读取任务执行记录。
#[tauri::command]
pub async fn task_executions(
    app: State<'_, App>,
    task_id: String,
    limit: Option<u32>,
) -> Result<Vec<TaskExecution>, CommandError> {
    let task_id = TaskId(parse_uuid(&task_id, "taskId")?);
    Ok(app
        .context()
        .services
        .tasks
        .executions(task_id, limit.unwrap_or(50))
        .await?)
}
