//! 转发映射与转发记录仓储实现。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{
    AccountId, ChatId, DomainError, ForwardFilters, ForwardLog, ForwardMapping, ForwardRepository,
    ForwardStats, ForwardStatus, ForwardStrategy, MappingId, MappingStatus, MessageId,
};
use time::OffsetDateTime;

use crate::convert::{from_json, from_millis, storage_error, to_json, to_millis, uuid_from_str};

const SELECT_MAPPINGS: &str = concat!(
    "SELECT id, account_id, source_chat_id, target_chat_ids, status, strategy, filters, ",
    "created_at, updated_at FROM forward_mappings WHERE account_id = ? ORDER BY created_at ASC"
);
const SELECT_MAPPING: &str = concat!(
    "SELECT id, account_id, source_chat_id, target_chat_ids, status, strategy, filters, ",
    "created_at, updated_at FROM forward_mappings WHERE id = ?"
);
const UPSERT_MAPPING: &str = concat!(
    "INSERT INTO forward_mappings (id, account_id, source_chat_id, target_chat_ids, status, ",
    "strategy, filters, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ",
    "ON CONFLICT(id) DO UPDATE SET source_chat_id = excluded.source_chat_id, ",
    "target_chat_ids = excluded.target_chat_ids, status = excluded.status, ",
    "strategy = excluded.strategy, filters = excluded.filters, updated_at = excluded.updated_at"
);
const SELECT_LOGS: &str = concat!(
    "SELECT id, mapping_id, account_id, source_chat_id, message_id, media_album_id, ",
    "target_chat_id, status, attempt, error, attempted_at FROM forward_logs ",
    "WHERE mapping_id = ? ORDER BY attempted_at DESC LIMIT ?"
);

/// SQLite 转发仓储。
#[derive(Debug, Clone)]
pub struct SqliteForwardRepository {
    pool: SqlitePool,
}

impl SqliteForwardRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct MappingRow {
    id: String,
    account_id: String,
    source_chat_id: i64,
    target_chat_ids: String,
    status: String,
    strategy: String,
    filters: String,
    created_at: i64,
    updated_at: i64,
}

impl TryFrom<MappingRow> for ForwardMapping {
    type Error = DomainError;

    fn try_from(row: MappingRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: MappingId(uuid_from_str(&row.id)?),
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            source_chat_id: ChatId(row.source_chat_id),
            target_chat_ids: from_json::<Vec<ChatId>>(&row.target_chat_ids)?,
            status: mapping_status_from_str(&row.status)?,
            strategy: strategy_from_str(&row.strategy)?,
            filters: from_json::<ForwardFilters>(&row.filters)?,
            created_at: from_millis(row.created_at)?,
            updated_at: from_millis(row.updated_at)?,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct LogRow {
    id: String,
    mapping_id: String,
    account_id: String,
    source_chat_id: i64,
    message_id: i64,
    media_album_id: i64,
    target_chat_id: i64,
    status: String,
    attempt: i64,
    error: Option<String>,
    attempted_at: i64,
}

impl TryFrom<LogRow> for ForwardLog {
    type Error = DomainError;

    fn try_from(row: LogRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: uuid_from_str(&row.id)?,
            mapping_id: MappingId(uuid_from_str(&row.mapping_id)?),
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            source_chat_id: ChatId(row.source_chat_id),
            message_id: MessageId(row.message_id),
            media_album_id: row.media_album_id,
            target_chat_id: ChatId(row.target_chat_id),
            status: forward_status_from_str(&row.status)?,
            attempt: u32::try_from(row.attempt)
                .map_err(|error| DomainError::Storage(format!("非法尝试次数: {error}")))?,
            error: row.error,
            attempted_at: from_millis(row.attempted_at)?,
        })
    }
}

#[async_trait]
impl ForwardRepository for SqliteForwardRepository {
    async fn list_mappings(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<ForwardMapping>, DomainError> {
        let rows = sqlx::query_as::<_, MappingRow>(SELECT_MAPPINGS)
            .bind(account_id.0.to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(ForwardMapping::try_from).collect()
    }

    async fn find_mapping(&self, id: MappingId) -> Result<Option<ForwardMapping>, DomainError> {
        let row = sqlx::query_as::<_, MappingRow>(SELECT_MAPPING)
            .bind(id.0.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(ForwardMapping::try_from).transpose()
    }

    async fn save_mapping(&self, mapping: &ForwardMapping) -> Result<(), DomainError> {
        sqlx::query(UPSERT_MAPPING)
            .bind(mapping.id.0.to_string())
            .bind(mapping.account_id.0.to_string())
            .bind(mapping.source_chat_id.0)
            .bind(to_json(&mapping.target_chat_ids)?)
            .bind(mapping_status_to_str(mapping.status))
            .bind(strategy_to_str(mapping.strategy))
            .bind(to_json(&mapping.filters)?)
            .bind(to_millis(mapping.created_at))
            .bind(to_millis(mapping.updated_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn delete_mapping(&self, id: MappingId) -> Result<bool, DomainError> {
        let result = sqlx::query("DELETE FROM forward_mappings WHERE id = ?")
            .bind(id.0.to_string())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected() > 0)
    }

    async fn append_log(&self, log: &ForwardLog) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO forward_logs (id, mapping_id, account_id, source_chat_id, message_id, \
             media_album_id, target_chat_id, status, attempt, error, attempted_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(log.id.to_string())
        .bind(log.mapping_id.0.to_string())
        .bind(log.account_id.0.to_string())
        .bind(log.source_chat_id.0)
        .bind(log.message_id.0)
        .bind(log.media_album_id)
        .bind(log.target_chat_id.0)
        .bind(forward_status_to_str(log.status))
        .bind(i64::from(log.attempt))
        .bind(&log.error)
        .bind(to_millis(log.attempted_at))
        .execute(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(())
    }

    async fn list_logs(
        &self,
        mapping_id: MappingId,
        limit: u32,
    ) -> Result<Vec<ForwardLog>, DomainError> {
        let rows = sqlx::query_as::<_, LogRow>(SELECT_LOGS)
            .bind(mapping_id.0.to_string())
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(ForwardLog::try_from).collect()
    }

    async fn has_delivered(
        &self,
        mapping_id: MappingId,
        message_id: MessageId,
        target_chat_id: ChatId,
    ) -> Result<bool, DomainError> {
        let found = sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM forward_logs WHERE mapping_id = ? AND message_id = ? \
             AND target_chat_id = ? AND status = 'succeeded' LIMIT 1",
        )
        .bind(mapping_id.0.to_string())
        .bind(message_id.0)
        .bind(target_chat_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(found.is_some())
    }

    async fn has_delivered_album(
        &self,
        mapping_id: MappingId,
        source_chat_id: ChatId,
        media_album_id: i64,
        target_chat_id: ChatId,
    ) -> Result<bool, DomainError> {
        let found = sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM forward_logs WHERE mapping_id = ? AND source_chat_id = ? \
             AND media_album_id = ? AND target_chat_id = ? AND status = 'succeeded' LIMIT 1",
        )
        .bind(mapping_id.0.to_string())
        .bind(source_chat_id.0)
        .bind(media_album_id)
        .bind(target_chat_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage_error)?;
        Ok(found.is_some())
    }

    async fn delivery_stats(&self, since: OffsetDateTime) -> Result<ForwardStats, DomainError> {
        let rows = sqlx::query_as::<_, (String, i64)>(
            "SELECT status, COUNT(*) FROM forward_logs WHERE attempted_at >= ? GROUP BY status",
        )
        .bind(to_millis(since))
        .fetch_all(&self.pool)
        .await
        .map_err(storage_error)?;
        let mut stats = ForwardStats::default();
        for (status, count) in rows {
            let count = u64::try_from(count)
                .map_err(|error| DomainError::Storage(format!("非法投递计数 {count}: {error}")))?;
            match forward_status_from_str(&status)? {
                ForwardStatus::Succeeded => stats.succeeded = count,
                ForwardStatus::Failed => stats.failed = count,
                ForwardStatus::Duplicate => stats.duplicate = count,
                ForwardStatus::Skipped => stats.skipped = count,
            }
        }
        Ok(stats)
    }
}

fn mapping_status_to_str(status: MappingStatus) -> &'static str {
    match status {
        MappingStatus::Enabled => "enabled",
        MappingStatus::Paused => "paused",
    }
}

fn mapping_status_from_str(value: &str) -> Result<MappingStatus, DomainError> {
    match value {
        "enabled" => Ok(MappingStatus::Enabled),
        "paused" => Ok(MappingStatus::Paused),
        other => Err(DomainError::Storage(format!("未知映射状态: {other}"))),
    }
}

fn strategy_to_str(strategy: ForwardStrategy) -> &'static str {
    match strategy {
        ForwardStrategy::Native => "native",
        ForwardStrategy::Copy => "copy",
    }
}

fn strategy_from_str(value: &str) -> Result<ForwardStrategy, DomainError> {
    match value {
        "native" => Ok(ForwardStrategy::Native),
        "copy" => Ok(ForwardStrategy::Copy),
        other => Err(DomainError::Storage(format!("未知转发策略: {other}"))),
    }
}

fn forward_status_to_str(status: ForwardStatus) -> &'static str {
    match status {
        ForwardStatus::Succeeded => "succeeded",
        ForwardStatus::Failed => "failed",
        ForwardStatus::Skipped => "skipped",
        ForwardStatus::Duplicate => "duplicate",
    }
}

fn forward_status_from_str(value: &str) -> Result<ForwardStatus, DomainError> {
    match value {
        "succeeded" => Ok(ForwardStatus::Succeeded),
        "failed" => Ok(ForwardStatus::Failed),
        "skipped" => Ok(ForwardStatus::Skipped),
        "duplicate" => Ok(ForwardStatus::Duplicate),
        other => Err(DomainError::Storage(format!("未知转发状态: {other}"))),
    }
}
