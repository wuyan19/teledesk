//! 领域层：实体、值对象、领域事件与仓储端口。
//!
//! 本 crate 是模块化单体的核心，不依赖任何内部 crate。其他模块只能依赖这里
//! 定义的类型和端口（见 `docs/Architecture.md` 3.3、5.1）。

mod account;
mod automation;
mod chat;
mod contact;
mod entity;
mod error;
mod event;
mod forwarding;
mod ids;
mod message;
mod monitoring;
mod phone;
mod ports;
mod task;
mod timestamp;

pub use account::{Account, AccountStatus};
pub use automation::{Action, AutomationRule, Condition, RuleExecution, Trigger};
pub use chat::{Chat, ChatKind};
pub use contact::Contact;
pub use entity::{MessageEntity, MessageEntityKind};
pub use error::DomainError;
pub use event::{DomainEvent, EVENT_SCHEMA_VERSION, EventEnvelope};
pub use forwarding::{
    ForwardFilters, ForwardLog, ForwardMapping, ForwardReplacement, ForwardRequest, ForwardStatus,
    ForwardStrategy, MappingStatus, apply_replacements, apply_replacements_with_entities,
    trim_blank_lines,
};
pub use ids::{AccountId, ChatId, MappingId, MessageId, RuleId, TaskId, UserId};
pub use message::{Message, MessageKind, MessageMedia};
pub use monitoring::{EventFilter, ForwardStats};
pub use phone::normalize_phone;
pub use ports::{
    AccountRepository, ChatRepository, ContactRepository, EventRepository, ForwardRepository,
    MessageRepository, RuleRepository, SettingsRepository, TaskRepository,
};
pub use task::{
    ExecutionStatus, ScheduledTask, TaskExecution, TaskOverview, TaskSchedule, TaskStatus, TaskType,
};
