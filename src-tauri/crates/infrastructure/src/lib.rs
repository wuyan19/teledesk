//! 基础设施层：配置、日志、文件路径与安全存储。
//!
//! 本 crate 不依赖任何业务 crate，只提供与平台能力相关的通用服务（架构 5.1）。

pub mod config;
pub mod logging;
pub mod paths;
pub mod proxy;
pub mod security;

pub use config::{AppConfig, ConfigError};
pub use logging::{LoggingError, LoggingGuard};
pub use paths::{AppPaths, PathError};
pub use proxy::{ProxyKind, ProxySettings};
pub use security::{SecretStore, SecurityError};
