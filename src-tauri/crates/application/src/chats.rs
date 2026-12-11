//! 会话用例。

use std::sync::Arc;

use teledesk_domain::{AccountId, Chat, ChatId, ChatRepository};
use teledesk_telegram_adapter::TelegramClientRegistry;

use crate::AppError;

/// 会话管理服务。
pub struct ChatService {
    chats: Arc<dyn ChatRepository>,
    clients: Arc<TelegramClientRegistry>,
}

impl ChatService {
    /// 创建服务。
    #[must_use]
    pub fn new(chats: Arc<dyn ChatRepository>, clients: Arc<TelegramClientRegistry>) -> Self {
        Self { chats, clients }
    }

    /// 列出账号的全部会话。
    pub async fn list(&self, account_id: AccountId) -> Result<Vec<Chat>, AppError> {
        Ok(self.chats.list_by_account(account_id).await?)
    }

    /// 读取会话详情。
    pub async fn get(
        &self,
        account_id: AccountId,
        chat_id: ChatId,
    ) -> Result<Option<Chat>, AppError> {
        Ok(self.chats.find(account_id, chat_id).await?)
    }

    /// 从 Telegram 拉取会话详情（简介、成员数）并刷新本地缓存。
    pub async fn detail(&self, account_id: AccountId, chat_id: ChatId) -> Result<Chat, AppError> {
        let client = self
            .clients
            .get(account_id)
            .ok_or(AppError::AccountNotConnected(account_id))?;
        let chat = client.get_chat_detail(chat_id).await?;
        self.chats.upsert(&chat).await?;
        Ok(chat)
    }

    /// 写入会话缓存。
    pub async fn upsert(&self, chat: &Chat) -> Result<(), AppError> {
        Ok(self.chats.upsert(chat).await?)
    }
}
