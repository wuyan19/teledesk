//! 系统事件仓储实现，用于事件监控与历史回放。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{AccountId, DomainError, EventEnvelope, EventRepository};

use crate::convert::{from_json, from_millis, storage_error, to_json, to_millis, uuid_from_str};

const SELECT_RECENT: &str = "SELECT event_id, event_type, version, account_id, payload, created_at \
     FROM system_events ORDER BY created_at DESC LIMIT ?";

/// SQLite 事件仓储。
#[derive(Debug, Clone)]
pub struct SqliteEventRepository {
    pool: SqlitePool,
}

impl SqliteEventRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct EventRow {
    event_id: String,
    event_type: String,
    version: i64,
    account_id: Option<String>,
    payload: String,
    created_at: i64,
}

impl TryFrom<EventRow> for EventEnvelope {
    type Error = DomainError;

    fn try_from(row: EventRow) -> Result<Self, Self::Error> {
        let version = u32::try_from(row.version)
            .map_err(|error| DomainError::Storage(format!("非法事件版本: {error}")))?;
        let account_id = row
            .account_id
            .as_deref()
            .map(|value| uuid_from_str(value).map(AccountId))
            .transpose()?;
        Ok(Self {
            event_id: uuid_from_str(&row.event_id)?,
            event_type: row.event_type,
            version,
            timestamp: from_millis(row.created_at)?,
            account_id,
            payload: from_json::<serde_json::Value>(&row.payload)?,
        })
    }
}

#[async_trait]
impl EventRepository for SqliteEventRepository {
    async fn append(&self, event: &EventEnvelope) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO system_events (event_id, event_type, version, account_id, payload, \
             created_at) VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(event.event_id.to_string())
        .bind(&event.event_type)
        .bind(i64::from(event.version))
        .bind(event.account_id.map(|account_id| account_id.0.to_string()))
        .bind(to_json(&event.payload)?)
        .bind(to_millis(event.timestamp))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    async fn list(&self, limit: u32) -> Result<Vec<EventEnvelope>, DomainError> {
        let rows = sqlx::query_as::<_, EventRow>(SELECT_RECENT)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(EventEnvelope::try_from).collect()
    }
}
