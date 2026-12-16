//! Tauri Command 注册入口。
//!
//! 本层只负责 IPC 参数/错误转换并调用 Application Service，不承载业务逻辑
//! （见 `docs/Architecture.md` 5.1、16）。

pub mod accounts;
pub mod chats;
pub mod contacts;
pub mod error;
pub mod forwarding;
pub mod monitoring;
pub mod rules;
pub mod system;
pub mod tasks;

pub use error::CommandError;
