//! 日志管理服务：读取按天滚动的日志文件，按级别、时间与关键词过滤并导出。
//!
//! 日志由 `infrastructure::logging` 写入；本服务只读取已落盘文件，不接触
//! TDLib 接收循环与数据库。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::AppError;

/// 默认返回条数。
pub const DEFAULT_LOG_LIMIT: u32 = 200;
/// 单次查询最多返回条数。
pub const MAX_LOG_LIMIT: u32 = 1000;
/// 单次导出的最大条数。
pub const MAX_EXPORT_LIMIT: u32 = 5000;

/// 日志查询条件。
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LogQuery {
    /// 最低日志级别（error / warn / info / debug / trace）；为空表示全部。
    pub level: Option<String>,
    /// 关键词，匹配消息、目标与原始行。
    pub keyword: Option<String>,
    /// 起始时间（含）。
    #[serde(with = "time::serde::rfc3339::option")]
    pub since: Option<OffsetDateTime>,
    /// 结束时间（含）。
    #[serde(with = "time::serde::rfc3339::option")]
    pub until: Option<OffsetDateTime>,
    /// 最多返回条数。
    pub limit: u32,
}

impl Default for LogQuery {
    fn default() -> Self {
        Self {
            level: None,
            keyword: None,
            since: None,
            until: None,
            limit: DEFAULT_LOG_LIMIT,
        }
    }
}

/// 一条日志。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    /// 记录时间。
    #[serde(with = "time::serde::rfc3339")]
    pub timestamp: OffsetDateTime,
    /// 级别，统一大写。
    pub level: String,
    /// 目标模块。
    pub target: Option<String>,
    /// 消息正文（含 scope 字段）。
    pub message: String,
    /// 来源文件名。
    pub file: String,
    /// 原始日志行，用于导出与排查。
    pub raw: String,
}

/// 日志导出结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogExport {
    /// 导出文件路径。
    pub path: String,
    /// 导出的日志条数。
    pub lines: usize,
}

/// 日志服务。
#[derive(Debug, Clone)]
pub struct LogService {
    directory: PathBuf,
}

impl LogService {
    /// 创建日志服务。
    #[must_use]
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    /// 按条件查询日志。
    pub async fn query(&self, query: LogQuery) -> Result<Vec<LogEntry>, AppError> {
        let query = normalize(query, MAX_LOG_LIMIT)?;
        let directory = self.directory.clone();
        let entries = tokio::task::spawn_blocking(move || read_entries(&directory, &query, false))
            .await
            .map_err(|error| AppError::Log(error.to_string()))??;
        Ok(entries)
    }

    /// 导出匹配日志的原始行到日志目录下的 `exports` 子目录（按时间升序）。
    pub async fn export(&self, query: LogQuery) -> Result<LogExport, AppError> {
        let query = normalize(query, MAX_EXPORT_LIMIT)?;
        let directory = self.directory.clone();
        let entries = tokio::task::spawn_blocking(move || read_entries(&directory, &query, true))
            .await
            .map_err(|error| AppError::Log(error.to_string()))??;
        if entries.is_empty() {
            return Err(
                teledesk_domain::DomainError::Validation("没有可导出的日志".to_owned()).into(),
            );
        }
        let lines = entries.len();
        let content = entries
            .into_iter()
            .map(|entry| entry.raw)
            .collect::<Vec<_>>()
            .join("\n");
        let directory = self.directory.clone();
        let path = tokio::task::spawn_blocking(move || write_export(&directory, &content))
            .await
            .map_err(|error| AppError::Log(error.to_string()))??;
        Ok(LogExport {
            path: path.display().to_string(),
            lines,
        })
    }
}

fn write_export(directory: &Path, content: &str) -> Result<PathBuf, AppError> {
    let exports = directory.join("exports");
    std::fs::create_dir_all(&exports)
        .map_err(|error| AppError::Log(format!("无法创建导出目录: {error}")))?;
    let millis = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    let path = exports.join(format!("teledesk-logs-{millis}.log"));
    std::fs::write(&path, content)
        .map_err(|error| AppError::Log(format!("无法写入导出文件: {error}")))?;
    Ok(path)
}

fn normalize(mut query: LogQuery, max_limit: u32) -> Result<LogQuery, AppError> {
    if query.limit == 0 {
        query.limit = DEFAULT_LOG_LIMIT;
    }
    query.limit = query.limit.min(max_limit);
    query.level = query
        .level
        .map(|level| level.trim().to_ascii_lowercase())
        .filter(|level| !level.is_empty());
    if let Some(level) = query.level.as_deref()
        && level_rank(level).is_none()
    {
        return Err(
            teledesk_domain::DomainError::Validation(format!("不支持的日志级别: {level}")).into(),
        );
    }
    query.keyword = query
        .keyword
        .map(|keyword| keyword.trim().to_owned())
        .filter(|keyword| !keyword.is_empty());
    if let (Some(since), Some(until)) = (query.since, query.until)
        && since > until
    {
        return Err(teledesk_domain::DomainError::Validation(
            "日志查询的起始时间不能晚于结束时间".to_owned(),
        )
        .into());
    }
    Ok(query)
}

fn read_entries(
    directory: &Path,
    query: &LogQuery,
    ascending: bool,
) -> Result<Vec<LogEntry>, AppError> {
    if !directory.exists() {
        return Ok(Vec::new());
    }

    let mut files = std::fs::read_dir(directory)
        .map_err(|error| AppError::Log(format!("无法读取日志目录: {error}")))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("teledesk"))
        .collect::<Vec<_>>();
    files.sort_by_key(|entry| {
        std::cmp::Reverse(
            entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH),
        )
    });

    let mut matched = Vec::new();
    for file in files {
        let name = file.file_name().to_string_lossy().into_owned();
        let Ok(bytes) = std::fs::read(file.path()) else {
            continue;
        };
        let content = String::from_utf8_lossy(&bytes);
        let mut entries = parse_file(&content, &name);
        // 新文件优先；单文件内按时间倒序扫描，达到条数后即可停止。
        for entry in entries.drain(..).rev() {
            if matches_query(&entry, query) {
                matched.push(entry);
                if matched.len() >= query.limit as usize {
                    break;
                }
            }
        }
        if matched.len() >= query.limit as usize {
            break;
        }
    }

    matched.sort_by(|left, right| {
        if ascending {
            left.timestamp.cmp(&right.timestamp)
        } else {
            right.timestamp.cmp(&left.timestamp)
        }
    });
    matched.truncate(query.limit as usize);
    Ok(matched)
}

fn parse_file(content: &str, file_name: &str) -> Vec<LogEntry> {
    let mut entries: Vec<LogEntry> = Vec::new();
    for line in content.lines() {
        if let Some(entry) = parse_line(line, file_name) {
            entries.push(entry);
        } else if let Some(previous) = entries.last_mut() {
            // 多行消息或堆栈：并入上一条记录，避免拆成无法解析的孤立行。
            previous.message.push('\n');
            previous.message.push_str(line);
            previous.raw.push('\n');
            previous.raw.push_str(line);
        }
    }
    entries
}

fn parse_line(line: &str, file_name: &str) -> Option<LogEntry> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{')
        && let Some(entry) = parse_json_line(trimmed, file_name)
    {
        return Some(entry);
    }
    parse_text_line(trimmed, file_name)
}

fn parse_json_line(line: &str, file_name: &str) -> Option<LogEntry> {
    let value: Value = serde_json::from_str(line).ok()?;
    let timestamp = value
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|value| OffsetDateTime::parse(value, &Rfc3339).ok())?;
    let level = value
        .get("level")
        .and_then(Value::as_str)
        .map(str::to_ascii_uppercase)?;
    let target = value
        .get("target")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let message = value
        .get("fields")
        .and_then(|fields| fields.get("message"))
        .and_then(Value::as_str)
        .or_else(|| value.get("message").and_then(Value::as_str))
        .unwrap_or("")
        .to_owned();
    Some(LogEntry {
        timestamp,
        level,
        target,
        message,
        file: file_name.to_owned(),
        raw: line.to_owned(),
    })
}

fn parse_text_line(line: &str, file_name: &str) -> Option<LogEntry> {
    let mut rest = line;
    let timestamp = parse_timestamp(take_token(&mut rest)?)?;
    let level = take_token(&mut rest)?.to_ascii_uppercase();
    level_rank(&level)?;
    let target_token = take_token(&mut rest)?;
    let (target, message) = match target_token.strip_suffix(':') {
        Some(target) => (Some(target.to_owned()), rest.trim_start().to_owned()),
        None => (
            None,
            format!("{target_token} {}", rest.trim_start())
                .trim()
                .to_owned(),
        ),
    };
    Some(LogEntry {
        timestamp,
        level,
        target,
        message,
        file: file_name.to_owned(),
        raw: line.to_owned(),
    })
}

fn take_token<'a>(input: &mut &'a str) -> Option<&'a str> {
    *input = input.trim_start();
    if input.is_empty() {
        return None;
    }
    let end = input.find(char::is_whitespace).unwrap_or(input.len());
    let token = &input[..end];
    *input = &input[end..];
    Some(token)
}

fn parse_timestamp(value: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value, &Rfc3339).ok()
}

fn matches_query(entry: &LogEntry, query: &LogQuery) -> bool {
    if let Some(level) = query.level.as_deref() {
        let Some(entry_rank) = level_rank(&entry.level) else {
            return false;
        };
        let Some(query_rank) = level_rank(level) else {
            return false;
        };
        if entry_rank > query_rank {
            return false;
        }
    }
    if let Some(since) = query.since
        && entry.timestamp < since
    {
        return false;
    }
    if let Some(until) = query.until
        && entry.timestamp > until
    {
        return false;
    }
    if let Some(keyword) = query.keyword.as_deref() {
        let keyword = keyword.to_lowercase();
        let target = entry.target.as_deref().unwrap_or("");
        if !entry.message.to_lowercase().contains(&keyword)
            && !target.to_lowercase().contains(&keyword)
            && !entry.raw.to_lowercase().contains(&keyword)
        {
            return false;
        }
    }
    true
}

/// 级别顺序：error < warn < info < debug < trace。
fn level_rank(level: &str) -> Option<u8> {
    match level.to_ascii_lowercase().as_str() {
        "error" => Some(0),
        "warn" | "warning" => Some(1),
        "info" => Some(2),
        "debug" => Some(3),
        "trace" => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_json_lines() {
        let plain = parse_line(
            "2026-12-16T12:03:02.123456Z  INFO teledesk: 数据库已就绪",
            "teledesk.2026-12-16",
        )
        .expect("普通日志应可解析");
        assert_eq!(plain.level, "INFO");
        assert_eq!(plain.target.as_deref(), Some("teledesk"));
        assert_eq!(plain.message, "数据库已就绪");

        let json = parse_line(
            r#"{"timestamp":"2026-12-16T12:03:02.123456Z","level":"WARN","target":"teledesk_app_core","fields":{"message":"事件积压"}}"#,
            "teledesk.2026-12-16",
        )
        .expect("JSON 日志应可解析");
        assert_eq!(json.level, "WARN");
        assert_eq!(json.message, "事件积压");
    }

    #[test]
    fn attaches_continuation_lines() {
        let entries = parse_file(
            "2026-12-16T12:03:02.123456Z  INFO teledesk: 第一行\n  第二行\n",
            "teledesk.2026-12-16",
        );
        assert_eq!(entries.len(), 1);
        assert!(entries[0].message.contains("第二行"));
    }

    #[test]
    fn filters_by_level_and_keyword() {
        let entries = [
            LogEntry {
                timestamp: OffsetDateTime::now_utc(),
                level: "INFO".to_owned(),
                target: Some("teledesk".to_owned()),
                message: "普通消息".to_owned(),
                file: "f".to_owned(),
                raw: "raw".to_owned(),
            },
            LogEntry {
                timestamp: OffsetDateTime::now_utc(),
                level: "ERROR".to_owned(),
                target: Some("teledesk".to_owned()),
                message: "连接失败".to_owned(),
                file: "f".to_owned(),
                raw: "raw".to_owned(),
            },
        ];
        let query = LogQuery {
            level: Some("warn".to_owned()),
            ..LogQuery::default()
        };
        assert_eq!(
            entries
                .iter()
                .filter(|entry| matches_query(entry, &query))
                .count(),
            1
        );
        let query = LogQuery {
            keyword: Some("连接".to_owned()),
            ..LogQuery::default()
        };
        assert_eq!(
            entries
                .iter()
                .filter(|entry| matches_query(entry, &query))
                .count(),
            1
        );
    }
}
