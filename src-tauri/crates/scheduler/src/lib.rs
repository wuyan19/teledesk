//! 定时任务调度。
//!
//! 调度器只负责时间与任务生命周期，业务判断由规则引擎负责（架构 4.2）。
//! 当前实现基于 Tokio interval 与一次性延迟任务；cron 表达式暂未接入。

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
        self.spawn_interval_after(task_id, Duration::ZERO, period, job)
    }

    /// 注册周期任务，首次执行在 `initial_delay` 之后；同一任务重复注册会替换旧任务。
    ///
    /// 用于启动恢复时按 `next_run_at` 对齐，避免每次启动立刻补跑一次。
    pub fn spawn_interval_after(
        &self,
        task_id: TaskId,
        initial_delay: Duration,
        period: Duration,
        job: Arc<dyn ScheduledJob>,
    ) -> Result<(), SchedulerError> {
        if period.is_zero() {
            return Err(SchedulerError::InvalidPeriod);
        }
        let handle = tokio::spawn(async move {
            let start = tokio::time::Instant::now() + initial_delay;
            let mut ticker = tokio::time::interval_at(start, period);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                if let Err(error) = job.run().await {
                    tracing::error!(%task_id, %error, "定时任务执行失败");
                }
            }
        });

        self.replace(task_id, handle);
        Ok(())
    }

    /// 注册一次性任务，在 `delay` 之后执行一次。
    ///
    /// 执行完成后任务会从运行列表移除；同一任务重复注册会替换旧任务。
    pub fn spawn_once_after(
        &self,
        task_id: TaskId,
        delay: Duration,
        job: Arc<dyn ScheduledJob>,
    ) -> Result<(), SchedulerError> {
        let handle = tokio::spawn(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            if let Err(error) = job.run().await {
                tracing::error!(%task_id, %error, "定时任务执行失败");
            }
        });
        self.replace(task_id, handle);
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
        let mut jobs = self.jobs();
        jobs.retain(|_, handle| !handle.is_finished());
        let mut ids: Vec<TaskId> = jobs.keys().copied().collect();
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

    fn replace(&self, task_id: TaskId, handle: JoinHandle<()>) {
        if let Some(previous) = self.jobs().insert(task_id, handle) {
            previous.abort();
        }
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

    #[tokio::test]
    async fn runs_once_after_delay_and_prunes_finished_job() {
        let scheduler = TokioScheduler::new();
        let task_id = TaskId::new();
        let job: Arc<dyn ScheduledJob> = Arc::new(CountingJob {
            runs: AtomicUsize::new(0),
        });

        scheduler
            .spawn_once_after(task_id, Duration::from_millis(5), job)
            .expect("应能注册一次性任务");
        assert_eq!(scheduler.running(), vec![task_id]);

        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(scheduler.running().is_empty());
    }
}
