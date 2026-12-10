//! 定时任务用例。实际调度装配在阶段 5 接入。

use std::sync::Arc;

use teledesk_domain::{ScheduledTask, TaskId, TaskRepository, TaskStatus};
use time::OffsetDateTime;

use crate::AppError;

/// 定时任务服务。
pub struct TaskService {
    tasks: Arc<dyn TaskRepository>,
}

impl TaskService {
    /// 创建服务。
    #[must_use]
    pub fn new(tasks: Arc<dyn TaskRepository>) -> Self {
        Self { tasks }
    }

    /// 列出全部任务。
    pub async fn list(&self) -> Result<Vec<ScheduledTask>, AppError> {
        Ok(self.tasks.list().await?)
    }

    /// 读取任务。
    pub async fn get(&self, task_id: TaskId) -> Result<ScheduledTask, AppError> {
        self.tasks
            .find(task_id)
            .await?
            .ok_or(AppError::TaskNotFound(task_id))
    }

    /// 新增或更新任务。
    pub async fn save(&self, task: &ScheduledTask) -> Result<(), AppError> {
        Ok(self.tasks.save(task).await?)
    }

    /// 启用或暂停任务。
    pub async fn set_status(
        &self,
        task_id: TaskId,
        status: TaskStatus,
    ) -> Result<ScheduledTask, AppError> {
        let mut task = self.get(task_id).await?;
        task.status = status;
        task.updated_at = OffsetDateTime::now_utc();
        self.tasks.save(&task).await?;
        Ok(task)
    }

    /// 删除任务。
    pub async fn delete(&self, task_id: TaskId) -> Result<bool, AppError> {
        Ok(self.tasks.delete(task_id).await?)
    }
}
