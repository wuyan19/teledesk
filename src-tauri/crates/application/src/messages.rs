//! 消息用例。

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use teledesk_domain::{AccountId, ChatId, DomainError, DomainEvent, Message, MessageRepository};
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

    /// 在会话内搜索消息：优先使用 Telegram 服务端搜索，离线时回退本地索引。
    pub async fn search(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, AppError> {
        let keyword = normalize_keyword(keyword)?;

        let Some(client) = self.clients.get(account_id) else {
            return Ok(self
                .messages
                .search(account_id, chat_id, &keyword, limit)
                .await?);
        };

        match client.search_chat_messages(chat_id, &keyword, limit).await {
            Ok(messages) => {
                self.cache(&messages).await;
                Ok(messages)
            }
            Err(error) => {
                tracing::warn!(%account_id, chat_id = chat_id.0, %error, "服务端消息搜索失败，回退本地索引");
                Ok(self
                    .messages
                    .search(account_id, chat_id, &keyword, limit)
                    .await?)
            }
        }
    }

    /// 跨会话搜索消息：优先服务端，离线时回退本地索引。
    pub async fn search_all(
        &self,
        account_id: AccountId,
        keyword: &str,
        limit: u32,
    ) -> Result<Vec<Message>, AppError> {
        let keyword = normalize_keyword(keyword)?;

        let Some(client) = self.clients.get(account_id) else {
            return Ok(self
                .messages
                .search_account(account_id, &keyword, limit)
                .await?);
        };

        match client.search_messages(&keyword, limit).await {
            Ok(messages) => {
                self.cache(&messages).await;
                Ok(messages)
            }
            Err(error) => {
                tracing::warn!(%account_id, %error, "服务端全局搜索失败，回退本地索引");
                Ok(self
                    .messages
                    .search_account(account_id, &keyword, limit)
                    .await?)
            }
        }
    }

    /// 下载缩略图并编码为 data URL，供前端直接放进 `<img>`。
    pub async fn thumbnail(&self, account_id: AccountId, file_id: i64) -> Result<String, AppError> {
        if file_id <= 0 {
            return Err(AppError::MediaPreview("文件 ID 不合法".to_owned()));
        }
        let client = self
            .clients
            .get(account_id)
            .ok_or(AppError::AccountNotConnected(account_id))?;
        let path = client.download_file(file_id).await?;

        let bytes = tokio::task::spawn_blocking(move || std::fs::read(path))
            .await
            .map_err(|error| AppError::MediaPreview(error.to_string()))?
            .map_err(|error| AppError::MediaPreview(error.to_string()))?;
        if bytes.is_empty() {
            return Err(AppError::MediaPreview("缩略图文件为空".to_owned()));
        }

        Ok(format!(
            "data:{};base64,{}",
            sniff_image_mime(&bytes),
            BASE64.encode(bytes)
        ))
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
        let message = client.send_text_message(chat_id, text).await?;

        if let Err(error) = self.messages.append(&message).await {
            tracing::warn!(%error, chat_id = chat_id.0, "消息索引写入失败");
        }
        self.events.publish_domain_event(DomainEvent::NewMessage {
            message: message.clone(),
        })?;
        Ok(message)
    }

    /// 尽力把搜索结果写入本地索引，失败不影响搜索本身。
    async fn cache(&self, messages: &[Message]) {
        for message in messages {
            if let Err(error) = self.messages.append(message).await {
                tracing::debug!(%error, "搜索消息写入本地索引失败");
            }
        }
    }
}

fn normalize_keyword(keyword: &str) -> Result<String, AppError> {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return Err(DomainError::Validation("搜索关键词不能为空".to_owned()).into());
    }
    Ok(keyword.to_owned())
}

/// 按文件头识别图片类型；无法识别时退回二进制流。
fn sniff_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_image_headers() {
        assert_eq!(sniff_image_mime(&[0xff, 0xd8, 0xff, 0x00]), "image/jpeg");
        assert_eq!(sniff_image_mime(b"\x89PNG\r\n"), "image/png");
        assert_eq!(sniff_image_mime(b"GIF89a"), "image/gif");
        assert_eq!(sniff_image_mime(b"RIFF\0\0\0\0WEBPVP8 "), "image/webp");
        assert_eq!(sniff_image_mime(b"plain"), "application/octet-stream");
    }

    #[test]
    fn rejects_blank_keyword() {
        assert!(normalize_keyword("   ").is_err());
        assert_eq!(normalize_keyword(" 报告 ").expect("应可归一"), "报告");
    }
}
