//! Telegram 错误。适配层把 TDLib 错误统一映射到这里，不向业务层泄漏原始类型。

use thiserror::Error;

/// Telegram 集成层错误。
#[derive(Debug, Error)]
pub enum TelegramError {
    /// 客户端尚未连接。
    #[error("Telegram 客户端未连接: {0}")]
    NotConnected(String),
    /// TDLib 请求返回错误。
    #[error("Telegram 请求失败（{code}）: {message}")]
    Request {
        /// TDLib 错误码。
        code: i32,
        /// 错误描述。
        message: String,
    },
    /// 未完成授权。
    #[error("Telegram 授权未完成: {0}")]
    Unauthorized(String),
    /// TDLib 请求超时。
    #[error("TDLib 请求超时")]
    Timeout,
    /// 原生库加载或调用失败。
    #[error("TDLib 原生库不可用: {0}")]
    NativeLibrary(String),
    /// TDLib 返回了无法解析的数据。
    #[error("TDLib 协议错误: {0}")]
    Protocol(String),
    /// 当前实现不支持该操作。
    #[error("暂不支持的操作: {0}")]
    Unsupported(&'static str),
}
