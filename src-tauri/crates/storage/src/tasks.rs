//! 定时任务与执行记录仓储实现。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{
    DomainError, ExecutionStatus, ScheduledTask, TaskExecution, TaskId, TaskRepository,
    TaskSchedule, TaskStatus, TaskType,
};

use crate::convert::{from_json, from_millis, storage_error, to_json, to_millis, uuid_from_str};

const SELECT_ALL: &str = concat!(
    "SELECT id, name, task_type, schedule, status, last_run_at, next_run_at, created_at, ",
    "updated_at FROM scheduled_tasks ORDER BY created_at ASC"
);
const SELECT_ONE: &str = concat!(
    "SELECT id, name, task_type, schedule, status, last_run_at, next_run_at, created_at, ",
    "updated_at FROM scheduled_tasks WHERE id = ?"
);
const UPSERT: &str = concat!(
    "INSERT INTO scheduled_tasks (id, name, task_type, schedule, status, last_run_at, ",
    "next_run_at, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ",
    "ON CONFLICT(id) DO UPDATE SET name = excluded.name, task_type = excluded.task_type, ",
    "schedule = excluded.schedule, status = excluded.status, ",
    "last_run_at = excluded.last_run_at, next_run_at = excluded.next_run_at, ",
    "updated_at = excluded.updated_at"
);
const SELECT_EXECUTIONS: &str = concat!(
    "SELECT id, task_id, started_at, finished_at, status, error FROM task_executions ",
    "WHERE task_id = ? ORDER BY started_at DESC LIMIT ?"
);

/// SQLite 任务仓储。
#[derive(Debug, Clone)]
pub struct SqliteTaskRepository {
    pool: SqlitePool,
}

impl SqliteTaskRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct TaskRow {
    id: String,
    name: String,
    task_type: String,
    schedule: String,
    status: String,
    last_run_at: Option<i64>,
    next_run_at: Option<i64>,
    created_at: i64,
    updated_at: i64,
}

impl TryFrom<TaskRow> for ScheduledTask {
    type Error = DomainError;

    fn try_from(row: TaskRow) -> Result<Self, Self::Error> {
        let last_run_at = row.last_run_at.map(from_millis).transpose()?;
        let next_run_at = row.next_run_at.map(from_millis).transpose()?;
        Ok(Self {
            id: TaskId(uuid_from_str(&row.id)?),
            name: row.name,
            task_type: from_json::<TaskType>(&row.task_type)?,
            schedule: from_json::<TaskSchedule>(&row.schedule)?,
            status: task_status_from_str(&row.status)?,
            last_run_at,
            next_run_at,
            created_at: from_millis(row.created_at)?,
            updated_at: from_millis(row.updated_at)?,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ExecutionRow {
    id: String,
    task_id: String,
    started_at: i64,
    finished_at: Option<i64>,
    status: String,
    error: Option<String>,
}

impl TryFrom<ExecutionRow> for TaskExecution {
    type Error = DomainError;

    fn try_from(row: ExecutionRow) -> Result<Self, Self::Error> {
        let finished_at = row.finished_at.map(from_millis).transpose()?;
        Ok(Self {
            id: uuid_from_str(&row.id)?,
            task_id: TaskId(uuid_from_str(&row.task_id)?),
            started_at: from_millis(row.started_at)?,
            finished_at,
            status: execution_status_from_str(&row.status)?,
            error: row.error,
        })
    }
}

#[async_trait]
impl TaskRepository for SqliteTaskRepository {
    async fn list(&self) -> Result<Vec<ScheduledTask>, DomainError> {
        let rows = sqlx::query_as::<_, TaskRow>(SELECT_ALL)
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(ScheduledTask::try_from).collect()
    }

    async fn find(&self, id: TaskId) -> Result<Option<ScheduledTask>, DomainError> {
        let row = sqlx::query_as::<_, TaskRow>(SELECT_ONE)
            .bind(id.0.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(ScheduledTask::try_from).transpose()
    }

    async fn save(&self, task: &ScheduledTask) -> Result<(), DomainError> {
        sqlx::query(UPSERT)
            .bind(task.id.0.to_string())
            .bind(&task.name)
            .bind(to_json(&task.task_type)?)
            .bind(to_json(&task.schedule)?)
            .bind(task_status_to_str(task.status))
            .bind(task.last_run_at.map(to_millis))
            .bind(task.next_run_at.map(to_millis))
            .bind(to_millis(task.created_at))
            .bind(to_millis(task.updated_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn delete(&self, id: TaskId) -> Result<bool, DomainError> {
        let result = sqlx::query("DELETE FROM scheduled_tasks WHERE id = ?")
            .bind(id.0.to_string())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected() > 0)
    }

    async fn append_execution(&self, execution: &TaskExecution) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO task_executions (id, task_id, started_at, finished_at, status, error) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(execution.id.to_string())
        .bind(execution.task_id.0.to_string())
        .bind(to_millis(execution.started_at))
        .bind(execution.finished_at.map(to_millis))
        .bind(execution_status_to_str(execution.status))
        .bind(&execution.error)
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    async fn list_executions(
        &self,
        task_id: TaskId,
        limit: u32,
    ) -> Result<Vec<TaskExecution>, DomainError> {
        let rows = sqlx::query_as::<_, ExecutionRow>(SELECT_EXECUTIONS)
            .bind(task_id.0.to_string())
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(TaskExecution::try_from).collect()
    }
}

fn task_status_to_str(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Enabled => "enabled",
        TaskStatus::Paused => "paused",
        TaskStatus::Completed => "completed",
        TaskStatus::Failed => "failed",
    }
}

fn task_status_from_str(value: &str) -> Result<TaskStatus, DomainError> {
    match value {
        "enabled" => Ok(TaskStatus::Enabled),
        "paused" => Ok(TaskStatus::Paused),
        "completed" => Ok(TaskStatus::Completed),
        "failed" => Ok(TaskStatus::Failed),
        other => Err(DomainError::Storage(format!("未知任务状态: {other}"))),
    }
}

fn execution_status_to_str(status: ExecutionStatus) -> &'static str {
    match status {
        ExecutionStatus::Running => "running",
        ExecutionStatus::Succeeded => "succeeded",
        ExecutionStatus::Failed => "failed",
        ExecutionStatus::Cancelled => "cancelled",
    }
}

fn execution_status_from_str(value: &str) -> Result<ExecutionStatus, DomainError> {
    match value {
        "running" => Ok(ExecutionStatus::Running),
        "succeeded" => Ok(ExecutionStatus::Succeeded),
        "failed" => Ok(ExecutionStatus::Failed),
        "cancelled" => Ok(ExecutionStatus::Cancelled),
        other => Err(DomainError::Storage(format!("未知执行状态: {other}"))),
    }
}
