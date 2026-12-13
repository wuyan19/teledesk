//! 自动化规则事件订阅：把新消息交给 `RuleService` 求值并执行命中规则的动作。
//!
//! 与转发订阅者相互独立：两者各自持有 broadcast 接收端，规则执行慢不会阻塞
//! 转发；反过来，规则动作产生的新消息也不会在自己的订阅里再次求值（服务层
//! 会忽略账号自己发出的消息，见 ADR-007）。

use std::sync::Arc;

use teledesk_application::RuleService;
use teledesk_domain::DomainEvent;
use teledesk_event_bus::EventBus;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

/// 启动后台规则任务。
pub fn spawn(service: Arc<RuleService>, events: Arc<EventBus>) -> JoinHandle<()> {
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
                    if let Err(error) = service.execute_message(&message).await {
                        tracing::warn!(
                            %error,
                            account_id = %message.account_id,
                            chat_id = message.chat_id.0,
                            "自动化规则执行失败"
                        );
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "规则事件积压，部分新消息未参与规则求值");
                }
                Err(RecvError::Closed) => break,
            }
        }
        tracing::info!("自动化规则事件订阅已结束");
    })
}
