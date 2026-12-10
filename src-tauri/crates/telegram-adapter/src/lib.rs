//! Telegram 集成层：TDLib / rtdlib 的隔离边界。
//!
//! 阶段 1 固定抽象接口与客户端注册表；`rtdlib` 与 TDLib 原生库在阶段 2 接入。
//! 业务模块只允许依赖 [`TelegramClient`]，不允许依赖 `rtdlib`（架构 2.2、5.2）。

mod client;
mod error;
mod registry;
mod update;

pub use client::{AuthorizationState, TelegramClient};
pub use error::TelegramError;
pub use registry::TelegramClientRegistry;
pub use update::{ConnectionState, TelegramUpdate};

/// 与 `rtdlib` 锁定的 TDLib 版本。升级原生库时必须同步升级 `rtdlib` 并更新此处。
pub const TDLIB_VERSION: &str = "1.8.70";

/// 随应用分发的 TDLib 动态库文件名。
pub const TDLIB_LIBRARY: &str = "tdjson.dll";
