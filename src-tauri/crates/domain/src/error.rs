//! 领域错误。

use thiserror::Error;

/// 领域层错误。
#[derive(Debug, Error)]
pub enum DomainError {
    /// 实体不存在。
    #[error("实体不存在: {0}")]
    NotFound(String),
    /// 数据不满足业务约束。
    #[error("数据校验失败: {0}")]
    Validation(String),
    /// 与当前状态冲突。
    #[error("状态冲突: {0}")]
    Conflict(String),
    /// 存储层错误。
    #[error("存储错误: {0}")]
    Storage(String),
    /// 序列化或反序列化失败。
    #[error("序列化失败: {0}")]
    Serialization(String),
}
