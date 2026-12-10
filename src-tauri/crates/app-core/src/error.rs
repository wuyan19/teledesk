//! 装配与生命周期错误。

use teledesk_domain::DomainError;
use teledesk_infrastructure::PathError;
use teledesk_storage::StorageError;
use thiserror::Error;

/// 应用启动与关闭错误。
#[derive(Debug, Error)]
pub enum CoreError {
    /// 目录错误。
    #[error(transparent)]
    Path(#[from] PathError),
    /// 存储错误。
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// 领域错误。
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// 系统信号处理错误。
    #[error(transparent)]
    Signal(#[from] std::io::Error),
}
