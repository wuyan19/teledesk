//! 时间字段的 JSON 表示。
//!
//! 统一输出 RFC 3339（如 `2026-12-10T05:33:22Z`），保证前端 `Date.parse`
//! 与数据库毫秒精度转换一致；数据库存储仍使用 Unix 毫秒。

use serde::{Deserializer, Serializer};
use time::OffsetDateTime;

/// 单个时间的 RFC 3339 序列化。
pub(crate) fn serialize<S>(value: &OffsetDateTime, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    time::serde::rfc3339::serialize(value, serializer)
}

/// 单个时间的 RFC 3339 反序列化。
pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<OffsetDateTime, D::Error>
where
    D: Deserializer<'de>,
{
    time::serde::rfc3339::deserialize(deserializer)
}

/// 可选时间的 RFC 3339 序列化。
pub(crate) mod option {
    use serde::{Deserializer, Serializer};
    use time::OffsetDateTime;

    /// 序列化 `Option<OffsetDateTime>`。
    pub(crate) fn serialize<S>(
        value: &Option<OffsetDateTime>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        time::serde::rfc3339::option::serialize(value, serializer)
    }

    /// 反序列化 `Option<OffsetDateTime>`。
    pub(crate) fn deserialize<'de, D>(deserializer: D) -> Result<Option<OffsetDateTime>, D::Error>
    where
        D: Deserializer<'de>,
    {
        time::serde::rfc3339::option::deserialize(deserializer)
    }
}
