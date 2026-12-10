//! 消息转发业务。
//!
//! 转发模块只负责业务规则（映射、过滤、去重），不直接进行 Telegram 网络通信
//! （架构 10）。实际的发送与转发由 Application 层通过 Telegram Adapter 完成。

mod planner;

pub use planner::{ForwardPlan, ForwardPlanner};
