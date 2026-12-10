//! 存储层：SQLite 连接、迁移与仓储实现。
//!
//! 仓储端口定义在 `teledesk-domain`，本 crate 只负责 SQLite 实现。数据库升级
//! 必须通过 `migrations/` 下的迁移文件完成（架构 8、16）。

pub mod accounts;
pub mod chats;
pub mod contacts;
pub mod convert;
pub mod events;
pub mod forward;
pub mod messages;
pub mod rules;
pub mod settings;
pub mod tasks;

use std::path::Path;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use thiserror::Error;

/// SQLite 存储入口，持有连接池并提供各仓储实现。
#[derive(Debug, Clone)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// 打开（必要时创建）数据库文件，并配置 WAL 与忙等待超时。
    pub async fn connect(
        path: &Path,
        busy_timeout: Duration,
        wal: bool,
    ) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|source| StorageError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }

        let mut options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(busy_timeout);
        if wal {
            options = options
                .journal_mode(SqliteJournalMode::Wal)
                .synchronous(SqliteSynchronous::Normal);
        }

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        Ok(Self { pool })
    }

    /// 打开内存数据库，用于测试。
    pub async fn connect_in_memory() -> Result<Self, StorageError> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::query("PRAGMA foreign_keys = ON")
            .execute(&pool)
            .await?;
        Ok(Self { pool })
    }

    /// 执行数据库迁移。
    pub async fn migrate(&self) -> Result<(), StorageError> {
        sqlx::migrate!("./migrations").run(&self.pool).await?;
        Ok(())
    }

    /// 底层连接池。
    #[must_use]
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// 关闭连接池。
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// 账号仓储。
    #[must_use]
    pub fn accounts(&self) -> accounts::SqliteAccountRepository {
        accounts::SqliteAccountRepository::new(self.pool.clone())
    }

    /// 会话仓储。
    #[must_use]
    pub fn chats(&self) -> chats::SqliteChatRepository {
        chats::SqliteChatRepository::new(self.pool.clone())
    }

    /// 消息仓储。
    #[must_use]
    pub fn messages(&self) -> messages::SqliteMessageRepository {
        messages::SqliteMessageRepository::new(self.pool.clone())
    }

    /// 联系人仓储。
    #[must_use]
    pub fn contacts(&self) -> contacts::SqliteContactRepository {
        contacts::SqliteContactRepository::new(self.pool.clone())
    }

    /// 转发仓储。
    #[must_use]
    pub fn forward(&self) -> forward::SqliteForwardRepository {
        forward::SqliteForwardRepository::new(self.pool.clone())
    }

    /// 自动化规则仓储。
    #[must_use]
    pub fn rules(&self) -> rules::SqliteRuleRepository {
        rules::SqliteRuleRepository::new(self.pool.clone())
    }

    /// 定时任务仓储。
    #[must_use]
    pub fn tasks(&self) -> tasks::SqliteTaskRepository {
        tasks::SqliteTaskRepository::new(self.pool.clone())
    }

    /// 应用配置仓储。
    #[must_use]
    pub fn settings(&self) -> settings::SqliteSettingsRepository {
        settings::SqliteSettingsRepository::new(self.pool.clone())
    }

    /// 系统事件仓储。
    #[must_use]
    pub fn events(&self) -> events::SqliteEventRepository {
        events::SqliteEventRepository::new(self.pool.clone())
    }
}

/// 存储层错误。
#[derive(Debug, Error)]
pub enum StorageError {
    /// 创建目录失败。
    #[error("无法创建数据目录 {path}: {source}")]
    Io {
        /// 目录路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 数据库连接失败。
    #[error("数据库连接失败: {0}")]
    Sqlx(#[from] sqlx::Error),
    /// 数据库迁移失败。
    #[error("数据库迁移失败: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}
