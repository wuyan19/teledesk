//! Telegram 集成层：tdjson 动态加载与 TDLib 协议隔离。
//!
//! 业务模块只允许依赖 [`TdlibClient`] 与 [`TelegramClient`] 抽象，不直接依赖
//! TDLib 协议或 `tdjson`（架构 2.2、5.2）。原生库随应用分发，运行时从可执行
//! 文件目录加载。

mod client;
mod error;
mod registry;
mod tdjson;
mod tdlib;
mod update;

pub use client::{AuthorizationState, TelegramClient};
pub use error::TelegramError;
pub use registry::TelegramClientRegistry;
pub use tdlib::{
    AuthCodeInfo, ForwardedMessage, TdlibClient, TdlibConfig, TdlibProxy, TdlibProxyKind,
    TdlibUpdate, TelegramMe,
};
pub use update::{ConnectionState, TelegramUpdate};

/// 与 `tdjson` 原生库锁定的 TDLib 版本。升级原生库时必须同步验证协议并更新此处。
pub const TDLIB_VERSION: &str = "1.8.70";

/// 随应用分发的 TDLib 动态库文件名。
pub const TDLIB_LIBRARY: &str = "tdjson.dll";
