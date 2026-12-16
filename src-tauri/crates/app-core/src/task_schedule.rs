//! 定时规则核对循环：发现定时规则变化后同步托管任务，不在命令层做业务编排。

use std::sync::Arc;
use std::time::Duration;

use teledesk_application::TaskService;
use tokio::task::JoinHandle;

/// 启动定时规则核对任务；首轮立即执行，其后每秒检查一次。
pub fn spawn(service: Arc<TaskService>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if let Err(error) = service.reconcile().await {
                tracing::warn!(%error, "核对定时规则失败");
            }
        }
    })
}
