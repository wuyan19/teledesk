//! 定时任务调度。
//!
//! 调度器只负责时间与任务生命周期，业务判断由规则引擎负责（架构 4.2）。
//! 当前实现基于 Tokio interval，cron 表达式在阶段 5 接入。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use teledesk_domain::TaskId;
use thiserror::Error;
use tokio::task::JoinHandle;

/// 任务执行结果。失败原因仅用于日志，不改变调度周期。
pub type JobResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// 可被调度器周期执行的任务。
#[async_trait]
pub trait ScheduledJob: Send + Sync {
    /// 执行一次任务。
    async fn run(&self) -> JobResult;
}

/// 调度错误。
#[derive(Debug, Error)]
pub enum SchedulerError {
    /// 调度周期为 0。
    #[error("调度周期必须大于 0")]
    InvalidPeriod,
}

/// 基于 Tokio 的周期调度器。
#[derive(Debug, Default)]
pub struct TokioScheduler {
    jobs: Mutex<HashMap<TaskId, JoinHandle<()>>>,
}

impl TokioScheduler {
    /// 创建空调度器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册周期任务，首次执行立即发生；同一任务重复注册会替换旧任务。
    ///
    /// 必须在 Tokio 运行时内调用。
    pub fn spawn_interval(
        &self,
        task_id: TaskId,
        period: Duration,
        job: Arc<dyn ScheduledJob>,
    ) -> Result<(), SchedulerError> {
        if period.is_zero() {
            return Err(SchedulerError::InvalidPeriod);
        }

        let handle = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(period);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                if let Err(error) = job.run().await {
                    tracing::error!(%task_id, %error, "定时任务执行失败");
                }
            }
        });

        if let Some(previous) = self.jobs().insert(task_id, handle) {
            previous.abort();
        }
        Ok(())
    }

    /// 取消任务，返回是否存在该任务。
    pub fn cancel(&self, task_id: TaskId) -> bool {
        match self.jobs().remove(&task_id) {
            Some(handle) => {
                handle.abort();
                true
            }
            None => false,
        }
    }

    /// 当前登记的任务标识（有序）。
    #[must_use]
    pub fn running(&self) -> Vec<TaskId> {
        let mut ids: Vec<TaskId> = self.jobs().keys().copied().collect();
        ids.sort();
        ids
    }

    /// 停止所有任务。
    pub fn shutdown(&self) {
        for (_, handle) in self.jobs().drain() {
            handle.abort();
        }
    }

    fn jobs(&self) -> MutexGuard<'_, HashMap<TaskId, JoinHandle<()>>> {
        self.jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for TokioScheduler {
    fn drop(&mut self) {
        let mut jobs = self
            .jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (_, handle) in jobs.drain() {
            handle.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct CountingJob {
        runs: AtomicUsize,
    }

    #[async_trait]
    impl ScheduledJob for CountingJob {
        async fn run(&self) -> JobResult {
            self.runs.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[tokio::test]
    async fn rejects_zero_period() {
        let scheduler = TokioScheduler::new();
        let job: Arc<dyn ScheduledJob> = Arc::new(CountingJob {
            runs: AtomicUsize::new(0),
        });

        let result = scheduler.spawn_interval(TaskId::new(), Duration::ZERO, job);

        assert!(matches!(result, Err(SchedulerError::InvalidPeriod)));
    }

    #[tokio::test]
    async fn tracks_and_cancels_jobs() {
        let scheduler = TokioScheduler::new();
        let task_id = TaskId::new();
        let job: Arc<dyn ScheduledJob> = Arc::new(CountingJob {
            runs: AtomicUsize::new(0),
        });

        scheduler
            .spawn_interval(task_id, Duration::from_secs(3600), job)
            .expect("应能注册任务");
        assert_eq!(scheduler.running(), vec![task_id]);

        assert!(scheduler.cancel(task_id));
        assert!(scheduler.running().is_empty());
    }
}
