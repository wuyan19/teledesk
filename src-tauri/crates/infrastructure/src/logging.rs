//! 日志初始化：控制台 + 按天滚动文件。
//!
//! 禁止在日志中记录验证码、密码、二步验证密码和敏感会话数据（架构 4.3、8.1）。

use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::config::LoggingConfig;
use crate::paths::AppPaths;

/// 日志初始化返回值；进程存活期间必须持有，否则非阻塞写入线程会丢失日志。
#[derive(Debug)]
pub struct LoggingGuard {
    _worker: Option<tracing_appender::non_blocking::WorkerGuard>,
}

/// 初始化全局订阅器。
pub fn init(config: &LoggingConfig, paths: &AppPaths) -> Result<LoggingGuard, LoggingError> {
    let directory = config
        .directory
        .clone()
        .unwrap_or_else(|| paths.log_dir.clone());
    std::fs::create_dir_all(&directory).map_err(|source| LoggingError::Directory {
        path: directory.display().to_string(),
        source,
    })?;

    let file_appender = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("teledesk")
        .max_log_files(config.max_log_files)
        .build(&directory)
        .map_err(|error| LoggingError::Rolling(error.to_string()))?;
    let (file_writer, guard) = tracing_appender::non_blocking(file_appender);

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(config.level.clone()));

    let installed = if config.json {
        tracing_subscriber::registry()
            .with(filter)
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_writer(std::io::stdout),
            )
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_ansi(false)
                    .with_writer(file_writer),
            )
            .try_init()
    } else {
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
            .with(
                tracing_subscriber::fmt::layer()
                    .with_ansi(false)
                    .with_writer(file_writer),
            )
            .try_init()
    };
    installed.map_err(|error| LoggingError::Install(error.to_string()))?;

    Ok(LoggingGuard {
        _worker: Some(guard),
    })
}

/// 日志初始化错误。
#[derive(Debug, thiserror::Error)]
pub enum LoggingError {
    /// 创建日志目录失败。
    #[error("无法创建日志目录 {path}: {source}")]
    Directory {
        /// 目录路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 创建滚动文件失败。
    #[error("创建日志文件失败: {0}")]
    Rolling(String),
    /// 全局订阅器安装失败（通常意味着已初始化过）。
    #[error("日志初始化失败: {0}")]
    Install(String),
}
