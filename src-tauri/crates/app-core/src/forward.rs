//! 转发事件订阅：把新消息事件按相册聚合后交给 `ForwardService` 执行。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use teledesk_application::ForwardService;
use teledesk_domain::{AccountId, ChatId, DomainEvent, Message};
use teledesk_event_bus::EventBus;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

/// 相册聚合窗口：Telegram 会把相册拆成多条 `updateNewMessage`，需要在短时间内合并。
const ALBUM_WINDOW: Duration = Duration::from_millis(500);
/// 后台检查过期相册的间隔。
const FLUSH_INTERVAL: Duration = Duration::from_millis(150);

/// 同一相册的聚合键。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct AlbumKey {
    account_id: AccountId,
    chat_id: ChatId,
    album_id: i64,
}

#[derive(Debug)]
struct PendingAlbum {
    messages: Vec<Message>,
    deadline: Instant,
}

/// 相册消息缓冲。
#[derive(Debug, Default)]
struct AlbumBuffer {
    pending: HashMap<AlbumKey, PendingAlbum>,
}

impl AlbumBuffer {
    /// 加入一条相册消息；同一消息重复到达时忽略。
    fn push(&mut self, message: Message, now: Instant) {
        let key = AlbumKey {
            account_id: message.account_id,
            chat_id: message.chat_id,
            album_id: message.media_album_id,
        };
        let deadline = now + ALBUM_WINDOW;
        match self.pending.get_mut(&key) {
            Some(pending) => {
                if !pending
                    .messages
                    .iter()
                    .any(|existing| existing.id == message.id)
                {
                    pending.messages.push(message);
                }
                pending.deadline = deadline;
            }
            None => {
                self.pending.insert(
                    key,
                    PendingAlbum {
                        messages: vec![message],
                        deadline,
                    },
                );
            }
        }
    }

    /// 取出已经到达聚合窗口的相册批次。
    fn flush_due(&mut self, now: Instant) -> Vec<Vec<Message>> {
        let due: Vec<AlbumKey> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.deadline <= now)
            .map(|(key, _)| *key)
            .collect();

        let mut batches = Vec::with_capacity(due.len());
        for key in due {
            if let Some(mut pending) = self.pending.remove(&key) {
                pending.messages.sort_by_key(|message| message.id.0);
                batches.push(pending.messages);
            }
        }
        batches
    }
}

/// 启动后台转发任务。
///
/// 单条消息立即处理；带 `media_album_id` 的消息在短窗口内聚合，作为一次
/// `forwardMessages` 请求提交，避免相册被拆成多条独立消息。
pub fn spawn(service: Arc<ForwardService>, events: Arc<EventBus>) -> JoinHandle<()> {
    let mut receiver = events.subscribe();
    tokio::spawn(async move {
        let mut albums = AlbumBuffer::default();
        let mut ticker = tokio::time::interval(FLUSH_INTERVAL);
        loop {
            tokio::select! {
                event = receiver.recv() => {
                    match event {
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
                            if message.media_album_id == 0 {
                                if let Err(error) = service.dispatch(&message).await {
                                    tracing::warn!(%error, "转发调度失败");
                                }
                            } else {
                                albums.push(message, Instant::now());
                            }
                        }
                        Err(RecvError::Lagged(skipped)) => {
                            tracing::warn!(skipped, "转发事件积压，部分新消息未处理");
                        }
                        Err(RecvError::Closed) => break,
                    }
                }
                _ = ticker.tick() => {
                    for batch in albums.flush_due(Instant::now()) {
                        if let Err(error) = service.dispatch_album(&batch).await {
                            tracing::warn!(%error, "相册转发调度失败");
                        }
                    }
                }
            }
        }
        tracing::info!("转发事件订阅已结束");
    })
}

#[cfg(test)]
mod tests {
    use teledesk_domain::{MessageId, MessageKind, UserId};
    use time::OffsetDateTime;

    use super::*;

    fn album_message(id: i64, album_id: i64) -> Message {
        let mut message = Message::new(
            MessageId(id),
            ChatId(-100),
            AccountId::new(),
            Some(UserId(42)),
            MessageKind::Photo,
            Some("说明".to_owned()),
            OffsetDateTime::now_utc(),
        );
        message.media_album_id = album_id;
        message
    }

    #[test]
    fn groups_album_items_into_one_batch() {
        let start = Instant::now();
        let mut buffer = AlbumBuffer::default();
        let first = album_message(10, 7);
        let account_id = first.account_id;
        buffer.push(first, start);
        let mut second = album_message(11, 7);
        second.account_id = account_id;
        buffer.push(second, start + Duration::from_millis(100));

        assert!(
            buffer
                .flush_due(start + Duration::from_millis(200))
                .is_empty(),
            "窗口内不应提前刷新"
        );
        let batches = buffer.flush_due(start + Duration::from_millis(700));
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].len(), 2);
        assert_eq!(batches[0][0].id, MessageId(10));
    }

    #[test]
    fn separates_different_albums_and_drops_duplicates() {
        let start = Instant::now();
        let mut buffer = AlbumBuffer::default();
        let first = album_message(10, 1);
        let account_id = first.account_id;
        buffer.push(first.clone(), start);
        buffer.push(first, start + Duration::from_millis(10));
        let mut other = album_message(11, 2);
        other.account_id = account_id;
        buffer.push(other, start + Duration::from_millis(20));

        let batches = buffer.flush_due(start + Duration::from_millis(800));
        assert_eq!(batches.len(), 2);
        assert!(
            batches.iter().all(|batch| batch.len() == 1),
            "重复项应被忽略，不同相册应分批: {batches:?}"
        );
    }
}
