//! 消息用例。

use std::sync::Arc;

use teledesk_domain::{AccountId, ChatId, DomainEvent, Message, MessageRepository};
use teledesk_event_bus::EventBus;
use teledesk_telegram_adapter::TelegramClientRegistry;

use crate::AppError;

/// 消息管理服务。
pub struct MessageService {
    messages: Arc<dyn MessageRepository>,
    clients: Arc<TelegramClientRegistry>,
    events: Arc<EventBus>,
}

impl MessageService {
    /// 创建服务。
    #[must_use]
    pub fn new(
        messages: Arc<dyn MessageRepository>,
        clients: Arc<TelegramClientRegistry>,
        events: Arc<EventBus>,
    ) -> Self {
        Self {
            messages,
            clients,
            events,
        }
    }

    /// 读取会话内最近的消息索引。
    pub async fn list(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, AppError> {
        Ok(self
            .messages
            .list_by_chat(account_id, chat_id, limit)
            .await?)
    }

    /// 在会话内搜索消息索引。
    pub async fn search(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, AppError> {
        Ok(self
            .messages
            .search(account_id, chat_id, keyword, limit)
            .await?)
    }

    /// 发送文本消息：通过 Telegram Adapter 发送，再写入本地索引并广播事件。
    pub async fn send_text(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        text: &str,
    ) -> Result<Message, AppError> {
        let client = self
            .clients
            .get(account_id)
            .ok_or(AppError::AccountNotConnected(account_id))?;
        let message = client.send_message(chat_id, text).await?;

        if let Err(error) = self.messages.append(&message).await {
            tracing::warn!(%error, chat_id = chat_id.0, "消息索引写入失败");
        }
        self.events.publish_domain_event(DomainEvent::NewMessage {
            message: message.clone(),
        })?;
        Ok(message)
    }
}
