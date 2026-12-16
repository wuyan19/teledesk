//! 应用装配与生命周期。
//!
//! 启动顺序遵循架构第 11 章：配置 → 数据库 → 事件总线 → Telegram 客户端 →
//! 调度器 → 业务服务。后台服务不依赖前端页面是否打开。

mod context;
mod error;
mod event_log;
mod forward;
mod rules;
mod runtime;
mod task_schedule;

pub use context::{AppContext, Services};
pub use error::CoreError;
pub use runtime::App;
