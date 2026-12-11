//! 转发事件订阅：把新消息事件交给 `ForwardService` 执行。

use std::sync::Arc;

use teledesk_application::ForwardService;
use teledesk_domain::DomainEvent;
use teledesk_event_bus::EventBus;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

/// 启动后台转发任务。
///
/// 订阅事件总线并串行处理新消息：单条消息内部的多个目标顺序执行，
/// 避免对 Telegram 造成突发压力；单个目标失败只影响自身。
pub fn spawn(service: Arc<ForwardService>, events: Arc<EventBus>) -> JoinHandle<()> {
    let mut receiver = events.subscribe();
    tokio::spawn(async move {
        loop {
            match receiver.recv().await {
                Ok(envelope) => {
                    if envelope.event_type != "message.new" {
                        continue;
                    }
                    let Ok(DomainEvent::NewMessage { message }) =
                        serde_json::from_value::<DomainEvent>(envelope.payload.clone())
                    else {
                        tracing::warn!("message.new 事件负载无法解析为消息");
                        continue;
                    };
                    if let Err(error) = service.dispatch(&message).await {
                        tracing::warn!(%error, "转发调度失败");
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "转发事件积压，部分新消息未处理");
                }
                Err(RecvError::Closed) => break,
            }
        }
        tracing::info!("转发事件订阅已结束");
    })
}
