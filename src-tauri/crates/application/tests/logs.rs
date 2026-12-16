//! 日志服务测试：从日志目录读取、过滤并导出真实文件。

use std::path::PathBuf;

use teledesk_application::{LogQuery, LogService};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

fn temporary_directory() -> PathBuf {
    let unique = format!(
        "teledesk-logs-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("系统时间应晚于 Unix 纪元")
            .as_nanos()
    );
    std::env::temp_dir().join(unique)
}

fn timestamp(value: &str) -> OffsetDateTime {
    OffsetDateTime::parse(value, &Rfc3339).expect("测试时间应合法")
}

#[tokio::test]
async fn reads_filters_and_exports_log_files() {
    let directory = temporary_directory();
    std::fs::create_dir_all(&directory).expect("创建临时日志目录应成功");
    std::fs::write(
        directory.join("teledesk.2026-12-16"),
        "2026-12-16T10:00:00Z  INFO teledesk: 第一条\n\
         2026-12-16T10:01:00Z  WARN teledesk_app_core: 连接重试\n",
    )
    .expect("写入日志文件应成功");
    std::fs::write(
        directory.join("teledesk.2026-12-17"),
        "2026-12-16T11:00:00Z ERROR teledesk: 发送失败\n",
    )
    .expect("写入日志文件应成功");
    std::fs::write(directory.join("notes.txt"), "应被忽略").expect("写入干扰文件应成功");

    let service = LogService::new(directory.clone());
    let all = service
        .query(LogQuery::default())
        .await
        .expect("查询日志应成功");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].level, "ERROR", "应按时间倒序返回");

    let warnings = service
        .query(LogQuery {
            level: Some("warn".to_owned()),
            ..LogQuery::default()
        })
        .await
        .expect("按级别查询应成功");
    assert_eq!(warnings.len(), 2);
    assert!(warnings.iter().all(|entry| entry.level != "INFO"));

    let keyword = service
        .query(LogQuery {
            keyword: Some("连接".to_owned()),
            ..LogQuery::default()
        })
        .await
        .expect("按关键词查询应成功");
    assert_eq!(keyword.len(), 1);
    assert_eq!(keyword[0].level, "WARN");

    let recent = service
        .query(LogQuery {
            since: Some(timestamp("2026-12-16T10:30:00Z")),
            ..LogQuery::default()
        })
        .await
        .expect("按时间查询应成功");
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].message, "发送失败");

    let exported = service
        .export(LogQuery {
            keyword: Some("连接".to_owned()),
            ..LogQuery::default()
        })
        .await
        .expect("导出日志应成功");
    assert_eq!(exported.lines, 1);
    assert!(exported.path.contains("exports"));
    let content = std::fs::read_to_string(&exported.path).expect("应能读取导出文件");
    assert!(content.contains("WARN teledesk_app_core: 连接重试"));
    assert!(!content.contains("发送失败"));

    assert!(
        service
            .query(LogQuery {
                level: Some("verbose".to_owned()),
                ..LogQuery::default()
            })
            .await
            .is_err(),
        "非法级别应被拒绝"
    );

    std::fs::remove_dir_all(&directory).expect("清理临时目录应成功");
}
