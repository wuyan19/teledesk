//! 应用配置（TOML）。
//!
//! 配置只保存启动所需的非敏感参数。API Hash、二步验证密码等敏感信息在阶段 2
//! 改由系统密钥存储保管（架构 8.1）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::paths::AppPaths;
use crate::proxy::ProxyKind;

/// 配置文件结构版本。
pub const CONFIG_VERSION: u32 = 1;

/// 发布构建注入的 Telegram API ID（编译期常量）。
///
/// 由 CI 通过 `TELEDESK_TELEGRAM_API_ID` 环境变量在编译时写入二进制，
/// 仓库中不保存任何凭据；本地构建未提供时为空字符串。
pub const BUILTIN_TELEGRAM_API_ID: &str = match option_env!("TELEDESK_TELEGRAM_API_ID") {
    Some(value) => value,
    None => "",
};

/// 发布构建注入的 Telegram API Hash（编译期常量），来源同 [`BUILTIN_TELEGRAM_API_ID`]。
pub const BUILTIN_TELEGRAM_API_HASH: &str = match option_env!("TELEDESK_TELEGRAM_API_HASH") {
    Some(value) => value,
    None => "",
};

/// 应用配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// 配置结构版本。
    pub version: u32,
    /// Telegram 参数。
    pub telegram: TelegramConfig,
    /// 数据库参数。
    pub database: DatabaseConfig,
    /// 日志参数。
    pub logging: LoggingConfig,
    /// 事件监控参数。
    pub events: EventsConfig,
    /// 代理参数；为空表示直连。
    pub proxy: Option<ProxyConfig>,
    /// 启动行为。
    pub startup: StartupConfig,
}

/// Telegram API 参数。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TelegramConfig {
    /// Telegram API ID。
    pub api_id: i32,
    /// Telegram API Hash；阶段 2 迁移到系统密钥存储。
    pub api_hash: String,
    /// TDLib 数据根目录；为空时使用应用数据目录下的 `tdlib`。
    pub data_dir: Option<PathBuf>,
}

/// 数据库参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DatabaseConfig {
    /// 数据库文件路径；为空时使用应用数据目录下的 `teledesk.db`。
    pub path: Option<PathBuf>,
    /// 忙等待超时（毫秒）。
    pub busy_timeout_ms: u64,
    /// 是否启用 WAL 模式。
    pub wal: bool,
}

/// 日志参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoggingConfig {
    /// 日志级别或过滤表达式。
    pub level: String,
    /// 日志目录；为空时使用应用数据目录下的 `logs`。
    pub directory: Option<PathBuf>,
    /// 是否输出 JSON 日志。
    pub json: bool,
    /// 保留的日志文件数量。
    pub max_log_files: usize,
}

/// 事件监控与历史保留参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EventsConfig {
    /// 系统事件保留天数；小于 1 时按 1 天处理。
    pub retention_days: u32,
}

/// 代理参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProxyConfig {
    /// 代理类型：`http` 或 `socks5`。
    pub kind: ProxyKind,
    /// 代理服务器。
    pub server: String,
    /// 端口。
    pub port: u16,
    /// 用户名。
    pub username: Option<String>,
    /// 密码。
    pub password: Option<String>,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self {
            kind: ProxyKind::Http,
            server: "127.0.0.1".to_owned(),
            port: 7890,
            username: None,
            password: None,
        }
    }
}

/// 启动行为。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartupConfig {
    /// 是否开机启动（阶段 6）。
    pub autostart: bool,
    /// 关闭窗口时是否最小化到托盘（阶段 6）。
    pub minimize_to_tray: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            telegram: TelegramConfig::default(),
            database: DatabaseConfig::default(),
            logging: LoggingConfig::default(),
            events: EventsConfig::default(),
            proxy: None,
            startup: StartupConfig::default(),
        }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            path: None,
            busy_timeout_ms: 5_000,
            wal: true,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_owned(),
            directory: None,
            json: false,
            max_log_files: 14,
        }
    }
}

impl Default for EventsConfig {
    fn default() -> Self {
        Self { retention_days: 7 }
    }
}

impl Default for StartupConfig {
    fn default() -> Self {
        Self {
            autostart: false,
            minimize_to_tray: true,
        }
    }
}

impl AppConfig {
    /// 从文件加载配置。
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.display().to_string(),
            source,
        })?;
        toml::from_str(&content).map_err(|source| ConfigError::Parse {
            path: path.display().to_string(),
            source,
        })
    }

    /// 保存配置；父目录不存在时自动创建。
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ConfigError::Directory {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content).map_err(|source| ConfigError::Write {
            path: path.display().to_string(),
            source,
        })
    }

    /// 加载配置；文件不存在时写入默认配置并返回。
    pub fn load_or_create(path: &Path) -> Result<Self, ConfigError> {
        if path.exists() {
            return Self::load(path);
        }
        let config = Self::default();
        config.save(path)?;
        Ok(config)
    }

    /// 用编译期内置凭据补齐空的 Telegram 配置。
    ///
    /// 发布包在构建时嵌入 API ID / Hash，用户装好即可登录；配置文件里显式填写的
    /// 值优先，便于本地开发或临时改用其他凭据。凭据只保留在内存中，不回写配置文件。
    pub fn apply_builtin_telegram(&mut self) {
        if self.telegram.api_id == 0
            && let Ok(api_id) = BUILTIN_TELEGRAM_API_ID.trim().parse::<i32>()
        {
            self.telegram.api_id = api_id;
        }
        if self.telegram.api_hash.trim().is_empty() {
            self.telegram.api_hash = BUILTIN_TELEGRAM_API_HASH.trim().to_owned();
        }
    }

    /// 实际使用的数据库文件。
    #[must_use]
    pub fn database_file(&self, paths: &AppPaths) -> PathBuf {
        self.database
            .path
            .clone()
            .unwrap_or_else(|| paths.database_file())
    }

    /// 实际使用的日志目录。
    #[must_use]
    pub fn log_directory(&self, paths: &AppPaths) -> PathBuf {
        self.logging
            .directory
            .clone()
            .unwrap_or_else(|| paths.log_dir.clone())
    }

    /// 实际使用的 TDLib 数据根目录。
    #[must_use]
    pub fn tdlib_root(&self, paths: &AppPaths) -> PathBuf {
        self.telegram
            .data_dir
            .clone()
            .unwrap_or_else(|| paths.data_dir.join("tdlib"))
    }
}

/// 配置错误。
#[derive(Debug, Error)]
pub enum ConfigError {
    /// 读取失败。
    #[error("读取配置失败 {path}: {source}")]
    Read {
        /// 文件路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 写入失败。
    #[error("写入配置失败 {path}: {source}")]
    Write {
        /// 文件路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
    /// 解析失败。
    #[error("解析配置失败 {path}: {source}")]
    Parse {
        /// 文件路径。
        path: String,
        /// TOML 错误。
        source: toml::de::Error,
    },
    /// 序列化失败。
    #[error("序列化配置失败: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// 创建目录失败。
    #[error("创建配置目录失败 {path}: {source}")]
    Directory {
        /// 目录路径。
        path: String,
        /// 底层错误。
        source: std::io::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_credentials_win_over_builtin_defaults() {
        let mut config = AppConfig::default();
        config.telegram.api_id = 12345;
        config.telegram.api_hash = "explicit-hash".to_owned();

        config.apply_builtin_telegram();

        assert_eq!(config.telegram.api_id, 12345);
        assert_eq!(config.telegram.api_hash, "explicit-hash");
    }

    #[test]
    fn builtin_defaults_stay_empty_without_ci_secrets() {
        // 本地/CI 测试未注入凭据时，不应凭空产生配置。
        let mut config = AppConfig::default();
        config.apply_builtin_telegram();

        assert_eq!(
            config.telegram.api_id,
            BUILTIN_TELEGRAM_API_ID.trim().parse().unwrap_or(0)
        );
        assert_eq!(config.telegram.api_hash, BUILTIN_TELEGRAM_API_HASH);
    }
}
