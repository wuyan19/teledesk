//! 领域类型与 SQLite 列值之间的转换约定。

use serde::Serialize;
use serde::de::DeserializeOwned;
use teledesk_domain::{DomainError, ExecutionStatus};
use time::OffsetDateTime;

/// 写入数据库的时间：Unix 毫秒。
#[must_use]
pub fn to_millis(value: OffsetDateTime) -> i64 {
    let millis = value.unix_timestamp_nanos() / 1_000_000;
    i64::try_from(millis).unwrap_or(if millis.is_negative() {
        i64::MIN
    } else {
        i64::MAX
    })
}

/// 从数据库读取时间。
pub fn from_millis(value: i64) -> Result<OffsetDateTime, DomainError> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(value) * 1_000_000)
        .map_err(|error| DomainError::Storage(format!("非法时间戳 {value}: {error}")))
}

/// 序列化为 JSON 列。
pub fn to_json<T: Serialize>(value: &T) -> Result<String, DomainError> {
    serde_json::to_string(value).map_err(|error| DomainError::Serialization(error.to_string()))
}

/// 从 JSON 列反序列化。
pub fn from_json<T: DeserializeOwned>(value: &str) -> Result<T, DomainError> {
    serde_json::from_str(value).map_err(|error| DomainError::Serialization(error.to_string()))
}

/// 布尔写入数据库。
#[must_use]
pub fn to_bool(value: bool) -> i64 {
    i64::from(value)
}

/// 布尔从数据库读取。
#[must_use]
pub fn from_bool(value: i64) -> bool {
    value != 0
}

/// 解析数据库中的 UUID 文本。
pub fn uuid_from_str(value: &str) -> Result<uuid::Uuid, DomainError> {
    uuid::Uuid::parse_str(value)
        .map_err(|error| DomainError::Storage(format!("非法 UUID {value}: {error}")))
}

/// 把 SQLx 错误映射为领域错误。
pub fn storage_error(error: sqlx::Error) -> DomainError {
    DomainError::Storage(error.to_string())
}

/// 执行状态写入数据库的文本。
#[must_use]
pub fn execution_status_to_str(status: ExecutionStatus) -> &'static str {
    match status {
        ExecutionStatus::Running => "running",
        ExecutionStatus::Succeeded => "succeeded",
        ExecutionStatus::Failed => "failed",
        ExecutionStatus::Cancelled => "cancelled",
    }
}

/// 从数据库文本解析执行状态。
pub fn execution_status_from_str(value: &str) -> Result<ExecutionStatus, DomainError> {
    match value {
        "running" => Ok(ExecutionStatus::Running),
        "succeeded" => Ok(ExecutionStatus::Succeeded),
        "failed" => Ok(ExecutionStatus::Failed),
        "cancelled" => Ok(ExecutionStatus::Cancelled),
        other => Err(DomainError::Storage(format!("未知执行状态: {other}"))),
    }
}
