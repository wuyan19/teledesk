//! Command 层错误。对前端只暴露稳定错误码与可读消息，不泄漏底层类型。

use serde::Serialize;
use teledesk_application::AppError;
use uuid::Uuid;

/// 命令错误。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    /// 稳定错误码，供前端分支处理。
    pub code: &'static str,
    /// 可读错误消息。
    pub message: String,
}

impl CommandError {
    /// 参数不合法。
    #[must_use]
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self {
            code: "invalid_input",
            message: message.into(),
        }
    }
}

impl From<AppError> for CommandError {
    fn from(error: AppError) -> Self {
        Self {
            code: "application",
            message: error.to_string(),
        }
    }
}

/// 解析前端传入的 UUID 参数。
pub fn parse_uuid(value: &str, field: &str) -> Result<Uuid, CommandError> {
    Uuid::parse_str(value)
        .map_err(|error| CommandError::invalid_input(format!("{field} 不是合法的 UUID: {error}")))
}
