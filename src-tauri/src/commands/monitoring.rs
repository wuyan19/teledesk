//! 事件监控、日志检索与运行统计命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_application::{LogEntry, LogExport, LogQuery, StatsOverview};
use teledesk_domain::{EventEnvelope, EventFilter};

use crate::commands::CommandError;

/// 按条件查询已持久化的系统事件。
#[tauri::command]
pub async fn list_events(
    app: State<'_, App>,
    filter: EventFilter,
) -> Result<Vec<EventEnvelope>, CommandError> {
    Ok(app.context().services.event_log.list(filter).await?)
}

/// 按条件查询日志文件。
#[tauri::command]
pub async fn list_logs(
    app: State<'_, App>,
    query: LogQuery,
) -> Result<Vec<LogEntry>, CommandError> {
    Ok(app.context().services.logs.query(query).await?)
}

/// 按相同条件导出日志原文。
#[tauri::command]
pub async fn export_logs(app: State<'_, App>, query: LogQuery) -> Result<LogExport, CommandError> {
    Ok(app.context().services.logs.export(query).await?)
}

/// 最近 24 小时运行概览与错误告警。
#[tauri::command]
pub async fn stats_overview(app: State<'_, App>) -> Result<StatsOverview, CommandError> {
    Ok(app.context().services.stats.overview().await?)
}
