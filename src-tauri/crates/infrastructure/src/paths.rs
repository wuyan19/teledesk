//! 应用目录布局。
//!
//! 账号数据、业务数据库、日志和缓存分属不同目录，避免混在一起（架构 8、16）。

use std::path::PathBuf;

use thiserror::Error;

/// 应用目录名。
pub const APP_DIR_NAME: &str = "Teledesk";

/// 覆盖应用根目录的环境变量，便于开发与测试。
pub const HOME_ENV: &str = "TELEDESK_HOME";

/// 应用使用的目录集合。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// 配置文件目录。
    pub config_dir: PathBuf,
    /// 业务数据目录（数据库、账号数据、媒体）。
    pub data_dir: PathBuf,
    /// 日志目录。
    pub log_dir: PathBuf,
    /// 缓存目录。
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// 解析平台默认目录；设置 `TELEDESK_HOME` 时全部目录都放在该根目录下。
    pub fn resolve() -> Result<Self, PathError> {
        if let Some(home) = std::env::var_os(HOME_ENV) {
            let home = PathBuf::from(home);
            return Ok(Self {
                config_dir: home.join("config"),
                data_dir: home.join("data"),
                log_dir: home.join("logs"),
                cache_dir: home.join("cache"),
            });
        }

        let config_dir = dirs::config_dir()
            .ok_or(PathError::Unavailable("配置"))?
            .join(APP_DIR_NAME);
        let data_dir = dirs::data_local_dir()
            .ok_or(PathError::Unavailable("数据"))?
            .join(APP_DIR_NAME);
        let cache_dir = dirs::cache_dir()
            .ok_or(PathError::Unavailable("缓存"))?
            .join(APP_DIR_NAME);

        Ok(Self {
            log_dir: data_dir.join("logs"),
            config_dir,
            data_dir,
            cache_dir,
        })
    }

    /// 创建全部目录。
    pub fn ensure(&self) -> Result<(), PathError> {
        for directory in [
            &self.config_dir,
            &self.data_dir,
            &self.log_dir,
            &self.cache_dir,
        ] {
            std::fs::create_dir_all(directory).map_err(|source| PathError::Create {
                path: directory.display().to_string(),
                source,
            })?;
        }
        Ok(())
    }

    /// 默认配置文件路径。
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// 默认业务数据库路径。
    #[must_use]
    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("teledesk.db")
    }

    /// 媒体文件目录。
    #[must_use]
    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }

    /// 某个账号独占的 TDLib 数据目录（架构 4.1、9）。
    #[must_use]
    pub fn tdlib_dir(&self, account_id: &str) -> PathBuf {
        self.data_dir.join("tdlib").join(account_id)
    }
}

/// 目录错误。
#[derive(Debug, Error)]
pub enum PathError {
    /// 平台未提供该目录。
    #[error("无法确定{0}目录")]
    Unavailable(&'static str),
    /// 创建目录失败。
    #[error("无法创建目录 {path}: {source}")]
    Create {
        /// 目录路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
}
