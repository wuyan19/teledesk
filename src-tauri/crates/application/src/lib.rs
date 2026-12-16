//! 应用层：用例编排与业务流程。
//!
//! 所有业务模块通过 Application Service 暴露能力；Tauri command 层只做 IPC
//! 转换并调用这些服务（架构 3.3、5.1、16）。

mod accounts;
mod chats;
mod contacts;
mod error;
mod events;
mod forwarding;
mod logs;
mod messages;
mod rules;
mod sessions;
mod stats;
mod tasks;

pub use accounts::AccountService;
pub use chats::ChatService;
pub use contacts::ContactService;
pub use error::AppError;
pub use events::EventService;
pub use forwarding::ForwardService;
pub use logs::{LogEntry, LogExport, LogQuery, LogService};
pub use messages::MessageService;
pub use rules::RuleService;
pub use sessions::{LoginCode, LoginManager, LoginState, TelegramSettings};
pub use stats::{StatsOverview, StatsService};
pub use tasks::TaskService;
