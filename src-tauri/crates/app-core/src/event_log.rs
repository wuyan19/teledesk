//! 事件监控订阅：把事件总线上的统一事件写入系统事件表。

use std::sync::Arc;
use std::time::Duration;

use teledesk_application::EventService;
use teledesk_event_bus::EventBus;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

/// 启动事件持久化任务，并定期清理超过保留期的历史事件。
pub fn spawn(service: Arc<EventService>, events: Arc<EventBus>) -> JoinHandle<()> {
    let mut receiver = events.subscribe();
    tokio::spawn(async move {
        if let Err(error) = service.prune().await {
            tracing::warn!(%error, "清理历史事件失败");
        }
        let mut maintenance = tokio::time::interval(Duration::from_secs(3600));
        maintenance.tick().await;
        loop {
            tokio::select! {
                event = receiver.recv() => match event {
                    Ok(envelope) => {
                        if let Err(error) = service.record(&envelope).await {
                            tracing::warn!(
                                %error,
                                event_type = %envelope.event_type,
                                "写入系统事件失败"
                            );
                        }
                    }
                    Err(RecvError::Lagged(skipped)) => {
                        tracing::warn!(skipped, "事件监控订阅滞后，部分事件未落库");
                    }
                    Err(RecvError::Closed) => break,
                },
                _ = maintenance.tick() => {
                    if let Err(error) = service.prune().await {
                        tracing::warn!(%error, "清理历史事件失败");
                    }
                }
            }
        }
        tracing::info!("事件监控订阅已结束");
    })
}
