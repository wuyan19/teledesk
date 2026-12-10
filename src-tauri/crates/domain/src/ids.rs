//! 领域标识类型。
//!
//! 内部标识（账号、映射、规则、任务）使用 UUID，Telegram 侧标识（会话、消息、
//! 用户）保留原始 64 位整数，避免与 Telegram 语义脱节。

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! uuid_id {
    ($(#[$outer:meta])* $name:ident) => {
        $(#[$outer])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// 生成新的随机标识。
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    };
}

macro_rules! numeric_id {
    ($(#[$outer:meta])* $name:ident) => {
        $(#[$outer])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub i64);

        impl From<i64> for $name {
            fn from(value: i64) -> Self {
                Self(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    };
}

uuid_id!(
    /// 本地账号标识；应用内唯一，与 Telegram 用户 ID 无关。
    AccountId
);
uuid_id!(
    /// 转发映射标识。
    MappingId
);
uuid_id!(
    /// 自动化规则标识。
    RuleId
);
uuid_id!(
    /// 定时任务标识。
    TaskId
);
numeric_id!(
    /// Telegram 会话标识，保留 TDLib 原始值。
    ChatId
);
numeric_id!(
    /// Telegram 消息标识，保留 TDLib 原始值。
    MessageId
);
numeric_id!(
    /// Telegram 用户标识，保留 TDLib 原始值。
    UserId
);
