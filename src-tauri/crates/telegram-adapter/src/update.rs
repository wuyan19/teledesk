//! TDLib 更新类型。
//!
//! 阶段 2 中，唯一的 Update Receiver 按接收顺序把这些更新交给 Dispatcher，
//! 再由 Dispatcher 转换为领域事件。业务模块不得自行创建接收循环（架构 5.3）。

use serde::{Deserialize, Serialize};
use teledesk_domain::{AccountId, Message};

use crate::AuthorizationState;

/// Telegram 连接状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    /// 未连接。
    #[default]
    Disconnected,
    /// 正在连接。
    Connecting,
    /// 连接正常。
    Ready,
    /// 已关闭。
    Closed,
}

/// 由 TDLib 更新整理出的内部更新。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TelegramUpdate {
    /// 授权状态变化。
    AuthorizationState {
        /// 账号。
        account_id: AccountId,
        /// 新状态。
        state: AuthorizationState,
    },
    /// 连接状态变化。
    ConnectionState {
        /// 账号。
        account_id: AccountId,
        /// 新状态。
        state: ConnectionState,
    },
    /// 新消息。
    NewMessage {
        /// 账号。
        account_id: AccountId,
        /// 消息。
        message: Message,
    },
    /// 消息编辑。
    MessageEdited {
        /// 账号。
        account_id: AccountId,
        /// 消息。
        message: Message,
    },
}
