//! 自动化规则引擎。
//!
//! 求值模型固定为 `Trigger → Condition → Action`（架构 4.2）。阶段 1 只实现基础
//! 触发器和条件，不包含可视化工作流编辑器。

mod engine;

pub use engine::{Evaluation, EvaluationContext, evaluate};
