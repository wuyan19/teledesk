//! 事件监控服务：按条件查询已持久化的系统事件，并按保留期清理。

use std::sync::Arc;

use teledesk_domain::{DomainError, EventEnvelope, EventFilter, EventRepository};
use time::{Duration, OffsetDateTime};

use crate::AppError;

/// 单次查询最多返回的事件数量。
pub const MAX_EVENT_LIMIT: u32 = 500;

/// 事件监控服务。
pub struct EventService {
    events: Arc<dyn EventRepository>,
    retention: Duration,
}

impl EventService {
    /// 创建服务。`retention_days` 为 0 时按 1 天处理。
    #[must_use]
    pub fn new(events: Arc<dyn EventRepository>, retention_days: u32) -> Self {
        Self {
            events,
            retention: Duration::days(i64::from(retention_days.max(1))),
        }
    }

    /// 持久化一条事件。
    pub async fn record(&self, event: &EventEnvelope) -> Result<(), AppError> {
        self.events.append(event).await?;
        Ok(())
    }

    /// 按条件查询事件。
    pub async fn list(&self, filter: EventFilter) -> Result<Vec<EventEnvelope>, AppError> {
        let filter = normalize(filter)?;
        Ok(self.events.query(&filter).await?)
    }

    /// 按条件统计事件数量。
    pub async fn count(&self, filter: EventFilter) -> Result<u64, AppError> {
        let filter = normalize(filter)?;
        Ok(self.events.count(&filter).await?)
    }

    /// 删除超过保留期的事件，返回删除数量。
    pub async fn prune(&self) -> Result<u64, AppError> {
        let before = OffsetDateTime::now_utc() - self.retention;
        Ok(self.events.prune(before).await?)
    }

    /// 保留期描述，供界面与日志使用。
    #[must_use]
    pub fn retention_days(&self) -> i64 {
        self.retention.whole_days()
    }
}

fn normalize(mut filter: EventFilter) -> Result<EventFilter, AppError> {
    if filter.limit == 0 {
        filter.limit = 1;
    }
    filter.limit = filter.limit.min(MAX_EVENT_LIMIT);
    filter.event_types = filter
        .event_types
        .into_iter()
        .map(|event_type| event_type.trim().to_owned())
        .filter(|event_type| !event_type.is_empty())
        .collect();
    filter.event_types.sort();
    filter.event_types.dedup();
    filter.keyword = filter
        .keyword
        .map(|keyword| keyword.trim().to_owned())
        .filter(|keyword| !keyword.is_empty());
    if let (Some(since), Some(until)) = (filter.since, filter.until)
        && since > until
    {
        return Err(
            DomainError::Validation("事件查询的起始时间不能晚于结束时间".to_owned()).into(),
        );
    }
    Ok(filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_empty_query() {
        let filter = EventFilter {
            limit: 0,
            event_types: vec!["  system.error ".to_owned(), String::new()],
            keyword: Some("  ".to_owned()),
            ..EventFilter::default()
        };
        let filter = normalize(filter).expect("默认查询应有效");
        assert_eq!(filter.limit, 1);
        assert_eq!(filter.event_types, vec!["system.error"]);
        assert!(filter.keyword.is_none());
    }
}
