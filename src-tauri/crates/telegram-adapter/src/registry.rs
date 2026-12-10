//! 多账号客户端注册表（架构第 9 章：每个账号独立 Client）。

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use teledesk_domain::AccountId;

use crate::TelegramClient;

/// 账号到 Telegram 客户端的映射。
///
/// 不同账号共享业务模块，但不能混淆各自的客户端、授权状态和数据目录。
#[derive(Default)]
pub struct TelegramClientRegistry {
    clients: RwLock<HashMap<AccountId, Arc<dyn TelegramClient>>>,
}

impl TelegramClientRegistry {
    /// 创建空注册表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册（或替换）账号客户端，返回被替换的旧实例。
    pub fn register(
        &self,
        account_id: AccountId,
        client: Arc<dyn TelegramClient>,
    ) -> Option<Arc<dyn TelegramClient>> {
        self.write().insert(account_id, client)
    }

    /// 移除账号客户端。
    pub fn remove(&self, account_id: AccountId) -> Option<Arc<dyn TelegramClient>> {
        self.write().remove(&account_id)
    }

    /// 获取账号客户端。
    #[must_use]
    pub fn get(&self, account_id: AccountId) -> Option<Arc<dyn TelegramClient>> {
        self.read().get(&account_id).cloned()
    }

    /// 已注册的账号标识（有序，便于稳定展示）。
    #[must_use]
    pub fn account_ids(&self) -> Vec<AccountId> {
        let mut ids: Vec<AccountId> = self.read().keys().copied().collect();
        ids.sort();
        ids
    }

    /// 账号客户端快照，用于关闭流程。
    #[must_use]
    pub fn snapshot(&self) -> Vec<(AccountId, Arc<dyn TelegramClient>)> {
        let mut entries: Vec<(AccountId, Arc<dyn TelegramClient>)> = self
            .read()
            .iter()
            .map(|(account_id, client)| (*account_id, Arc::clone(client)))
            .collect();
        entries.sort_by_key(|(account_id, _)| *account_id);
        entries
    }

    /// 已注册账号数量。
    #[must_use]
    pub fn len(&self) -> usize {
        self.read().len()
    }

    /// 是否为空。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn read(&self) -> RwLockReadGuard<'_, HashMap<AccountId, Arc<dyn TelegramClient>>> {
        self.clients
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<AccountId, Arc<dyn TelegramClient>>> {
        self.clients
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl fmt::Debug for TelegramClientRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TelegramClientRegistry")
            .field("accounts", &self.len())
            .finish()
    }
}
