//! 系统事件仓储实现，用于事件监控与历史回放。

use async_trait::async_trait;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use teledesk_domain::{AccountId, DomainError, EventEnvelope, EventFilter, EventRepository};
use time::OffsetDateTime;

use crate::convert::{from_json, from_millis, storage_error, to_json, to_millis, uuid_from_str};

const SELECT_RECENT: &str = "SELECT event_id, event_type, version, account_id, payload, created_at \
     FROM system_events ORDER BY created_at DESC LIMIT ?";
const SELECT_EVENTS: &str = "SELECT event_id, event_type, version, account_id, payload, created_at \
     FROM system_events";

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

    async fn query(&self, filter: &EventFilter) -> Result<Vec<EventEnvelope>, DomainError> {
        let mut builder = QueryBuilder::<Sqlite>::new(SELECT_EVENTS);
        apply_filter(&mut builder, filter);
        builder.push(" ORDER BY created_at DESC LIMIT ");
        builder.push_bind(i64::from(filter.limit));
        let rows = builder
            .build_query_as::<EventRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(EventEnvelope::try_from).collect()
    }

    async fn count(&self, filter: &EventFilter) -> Result<u64, DomainError> {
        let mut builder = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM system_events");
        apply_filter(&mut builder, filter);
        let count = builder
            .build_query_scalar::<i64>()
            .fetch_one(&self.pool)
            .await
            .map_err(storage_error)?;
        u64::try_from(count)
            .map_err(|error| DomainError::Storage(format!("非法事件计数 {count}: {error}")))
    }

    async fn prune(&self, before: OffsetDateTime) -> Result<u64, DomainError> {
        let result = sqlx::query("DELETE FROM system_events WHERE created_at < ?")
            .bind(to_millis(before))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected())
    }
}

/// 把查询条件追加到 `WHERE` 子句。关键词按字面量匹配，转义 LIKE 通配符。
fn apply_filter(builder: &mut QueryBuilder<Sqlite>, filter: &EventFilter) {
    let mut clauses = 0_usize;
    if !filter.event_types.is_empty() {
        push_separator(builder, &mut clauses);
        builder.push("event_type IN (");
        for (index, event_type) in filter.event_types.iter().enumerate() {
            if index > 0 {
                builder.push(", ");
            }
            builder.push_bind(event_type.as_str());
        }
        builder.push(")");
    }
    if let Some(account_id) = filter.account_id {
        push_separator(builder, &mut clauses);
        builder.push("account_id = ");
        builder.push_bind(account_id.0.to_string());
    }
    if let Some(since) = filter.since {
        push_separator(builder, &mut clauses);
        builder.push("created_at >= ");
        builder.push_bind(to_millis(since));
    }
    if let Some(until) = filter.until {
        push_separator(builder, &mut clauses);
        builder.push("created_at <= ");
        builder.push_bind(to_millis(until));
    }
    if let Some(keyword) = filter
        .keyword
        .as_deref()
        .map(str::trim)
        .filter(|keyword| !keyword.is_empty())
    {
        push_separator(builder, &mut clauses);
        builder.push("(event_type LIKE ");
        let pattern = format!("%{}%", escape_like(keyword));
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR payload LIKE ");
        builder.push_bind(pattern);
        builder.push(" ESCAPE '\\')");
    }
}

fn push_separator(builder: &mut QueryBuilder<Sqlite>, clauses: &mut usize) {
    if *clauses == 0 {
        builder.push(" WHERE ");
    } else {
        builder.push(" AND ");
    }
    *clauses += 1;
}

fn escape_like(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
