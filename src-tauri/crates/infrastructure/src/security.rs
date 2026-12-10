//! 敏感信息安全存储。
//!
//! Windows 上使用 Credential Manager / DPAPI 的实现属于阶段 2 工作；当前提供
//! 明确的不可用实现，避免调用方误以为密钥已被保护（架构 8.1）。

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use thiserror::Error;

/// 密钥存储端口。
pub trait SecretStore: Send + Sync {
    /// 写入密钥。
    fn put(&self, key: &str, secret: &str) -> Result<(), SecurityError>;
    /// 读取密钥。
    fn get(&self, key: &str) -> Result<Option<String>, SecurityError>;
    /// 删除密钥，返回是否存在。
    fn delete(&self, key: &str) -> Result<bool, SecurityError>;
}

/// 安全存储错误。
#[derive(Debug, Error)]
pub enum SecurityError {
    /// 当前平台实现尚未接入。
    #[error("系统密钥存储尚未接入: {0}")]
    Unsupported(&'static str),
    /// 后端操作失败。
    #[error("安全存储操作失败: {0}")]
    Backend(String),
}

/// 未接入系统密钥存储时的实现。
#[derive(Debug, Default)]
pub struct UnavailableSecretStore;

impl SecretStore for UnavailableSecretStore {
    fn put(&self, _key: &str, _secret: &str) -> Result<(), SecurityError> {
        Err(SecurityError::Unsupported(
            "Windows DPAPI / Credential Manager 接入计划在阶段 2",
        ))
    }

    fn get(&self, _key: &str) -> Result<Option<String>, SecurityError> {
        Err(SecurityError::Unsupported(
            "Windows DPAPI / Credential Manager 接入计划在阶段 2",
        ))
    }

    fn delete(&self, _key: &str) -> Result<bool, SecurityError> {
        Err(SecurityError::Unsupported(
            "Windows DPAPI / Credential Manager 接入计划在阶段 2",
        ))
    }
}

/// 进程内明文实现，仅用于开发与测试，禁止用于生产数据。
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    entries: Mutex<HashMap<String, String>>,
}

impl MemorySecretStore {
    /// 创建空存储。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SecretStore for MemorySecretStore {
    fn put(&self, key: &str, secret: &str) -> Result<(), SecurityError> {
        self.entries().insert(key.to_owned(), secret.to_owned());
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<String>, SecurityError> {
        Ok(self.entries().get(key).cloned())
    }

    fn delete(&self, key: &str) -> Result<bool, SecurityError> {
        Ok(self.entries().remove(key).is_some())
    }
}
