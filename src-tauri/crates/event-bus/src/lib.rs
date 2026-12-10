//! 进程内事件总线。
//!
//! Telegram 更新、业务事件和系统事件统一经由此处分发（架构 3.3、5.3）。队列有界，
//! 消费过慢的订阅者会收到 `Lagged`，由订阅方决定重放或跳过，避免无界积压。

use std::sync::Arc;

use teledesk_domain::{DomainError, DomainEvent, EventEnvelope};
use tokio::sync::broadcast;

/// 默认队列容量。
pub const DEFAULT_CAPACITY: usize = 1024;

/// 事件发布结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishOutcome {
    /// 已投递给指定数量的订阅者。
    DeliveredTo(usize),
    /// 当前没有订阅者，事件被丢弃。
    NoSubscribers,
}

/// 基于 Tokio broadcast 的事件总线。
#[derive(Debug)]
pub struct EventBus {
    sender: broadcast::Sender<Arc<EventEnvelope>>,
    capacity: usize,
}

impl EventBus {
    /// 创建事件总线；容量为 0 时按 1 处理。
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        let (sender, _) = broadcast::channel(capacity);
        Self { sender, capacity }
    }

    /// 队列容量。
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 当前订阅者数量。
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.sender.receiver_count()
    }

    /// 发布已构造好的事件。
    pub fn publish(&self, event: EventEnvelope) -> PublishOutcome {
        match self.sender.send(Arc::new(event)) {
            Ok(delivered) => PublishOutcome::DeliveredTo(delivered),
            Err(_) => PublishOutcome::NoSubscribers,
        }
    }

    /// 构造并发布领域事件。
    pub fn publish_domain_event(&self, event: DomainEvent) -> Result<PublishOutcome, DomainError> {
        Ok(self.publish(event.into_envelope()?))
    }

    /// 订阅事件。
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<EventEnvelope>> {
        self.sender.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::broadcast::error::TryRecvError;

    use super::*;

    fn status_event(ready: bool) -> EventEnvelope {
        DomainEvent::SystemStatus { ready }
            .into_envelope()
            .expect("系统状态事件应可序列化")
    }

    #[tokio::test]
    async fn delivers_to_subscriber() {
        let bus = EventBus::new(8);
        let mut receiver = bus.subscribe();

        let outcome = bus.publish(status_event(true));

        assert_eq!(outcome, PublishOutcome::DeliveredTo(1));
        let received = receiver.recv().await.expect("应收到事件");
        assert_eq!(received.event_type, "system.status");
    }

    #[test]
    fn reports_no_subscribers() {
        let bus = EventBus::new(8);

        assert_eq!(
            bus.publish(status_event(true)),
            PublishOutcome::NoSubscribers
        );
    }

    #[test]
    fn slow_subscriber_observes_lag() {
        let bus = EventBus::new(2);
        let mut receiver = bus.subscribe();

        for _ in 0..3 {
            bus.publish(status_event(true));
        }

        let error = receiver.try_recv().expect_err("订阅者应检测到滞后");
        assert!(matches!(error, TryRecvError::Lagged(_)));
    }
}
