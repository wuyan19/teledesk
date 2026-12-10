//! Telegram 客户端抽象。实现由阶段 2 的 `rtdlib` 封装提供。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use teledesk_domain::{Chat, ChatId, ForwardRequest, Message};

use crate::TelegramError;

/// TDLib 授权状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorizationState {
    /// 客户端已关闭。
    #[default]
    Closed,
    /// 等待 TDLib 参数。
    WaitTdlibParameters,
    /// 等待手机号。
    WaitPhoneNumber,
    /// 等待验证码。
    WaitCode,
    /// 等待二步验证密码。
    WaitPassword,
    /// 授权完成。
    Ready,
    /// 正在退出登录。
    LoggingOut,
    /// 当前版本未处理的授权状态（例如邮件、注册、扫码等）。
    Unsupported,
}

/// 单个账号的 Telegram 客户端抽象。
///
/// 每个账号持有独立实现与独立 TDLib 数据目录（架构 4.1、9）；实现内部必须只有
/// 一个接收循环，并保证更新按序处理（架构 5.3）。
#[async_trait]
pub trait TelegramClient: Send + Sync {
    /// 建立连接。
    async fn connect(&self) -> Result<(), TelegramError>;
    /// 驱动授权流程（阶段 2 由 Authorization Manager 实现）。
    async fn authorize(&self) -> Result<(), TelegramError>;
    /// 查询当前授权状态。
    async fn authorization_state(&self) -> Result<AuthorizationState, TelegramError>;
    /// 读取会话列表。
    async fn get_chats(&self, limit: u32) -> Result<Vec<Chat>, TelegramError>;
    /// 读取会话内最近的消息。
    async fn get_messages(
        &self,
        chat_id: ChatId,
        limit: u32,
    ) -> Result<Vec<Message>, TelegramError>;
    /// 发送文本消息。
    async fn send_message(&self, chat_id: ChatId, text: &str) -> Result<Message, TelegramError>;
    /// 按请求转发消息。
    async fn forward_messages(&self, request: ForwardRequest) -> Result<(), TelegramError>;
    /// 关闭客户端。
    async fn close(&self) -> Result<(), TelegramError>;
}
