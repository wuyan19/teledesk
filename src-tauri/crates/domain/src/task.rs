//! 定时任务领域模型。调度器只负责时间与生命周期，业务判断属于规则引擎。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{MappingId, RuleId, TaskId};

/// 定时任务。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    /// 任务标识。
    pub id: TaskId,
    /// 任务名称。
    pub name: String,
    /// 任务类型。
    pub task_type: TaskType,
    /// 调度方式。
    pub schedule: TaskSchedule,
    /// 任务状态。
    pub status: TaskStatus,
    /// 最近执行时间。
    #[serde(default, with = "crate::timestamp::option")]
    pub last_run_at: Option<OffsetDateTime>,
    /// 下次执行时间。
    #[serde(default, with = "crate::timestamp::option")]
    pub next_run_at: Option<OffsetDateTime>,
    /// 创建时间。
    #[serde(with = "crate::timestamp")]
    pub created_at: OffsetDateTime,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 任务类型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskType {
    /// 执行某条转发映射。
    ForwardMapping {
        /// 映射标识。
        #[serde(rename = "mappingId", alias = "mapping_id")]
        mapping_id: MappingId,
    },
    /// 执行某条自动化规则。
    AutomationRule {
        /// 规则标识。
        #[serde(rename = "ruleId", alias = "rule_id")]
        rule_id: RuleId,
    },
}

/// 调度方式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskSchedule {
    /// 在指定时间执行一次。
    Once {
        /// 执行时间。
        at: OffsetDateTime,
    },
    /// 按固定间隔重复执行。
    Every {
        /// 间隔秒数。
        seconds: u64,
    },
}

/// 任务状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// 启用。
    #[default]
    Enabled,
    /// 暂停。
    Paused,
    /// 已完成。
    Completed,
    /// 失败。
    Failed,
}

/// 一次任务执行记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecution {
    /// 记录标识。
    pub id: Uuid,
    /// 所属任务。
    pub task_id: TaskId,
    /// 开始时间。
    #[serde(with = "crate::timestamp")]
    pub started_at: OffsetDateTime,
    /// 结束时间。
    #[serde(default, with = "crate::timestamp::option")]
    pub finished_at: Option<OffsetDateTime>,
    /// 执行状态。
    pub status: ExecutionStatus,
    /// 失败原因。
    pub error: Option<String>,
}

/// 执行状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    /// 运行中。
    Running,
    /// 成功。
    Succeeded,
    /// 失败。
    Failed,
    /// 已取消。
    Cancelled,
}

/// 调度页面使用的任务视图：附加关联账号与规则名称，便于跨账号展示。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskOverview {
    /// 任务本身。
    #[serde(flatten)]
    pub task: ScheduledTask,
    /// 关联规则所属账号；非规则任务为空。
    pub account_id: Option<crate::AccountId>,
    /// 关联规则名称；规则已被删除时为空。
    pub rule_name: Option<String>,
    /// 是否由定时触发的自动化规则托管；托管任务的状态随规则启停变化。
    pub managed: bool,
}
