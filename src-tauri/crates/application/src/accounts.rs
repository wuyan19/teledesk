//! 账号用例。

use std::sync::Arc;

use teledesk_domain::{Account, AccountId, AccountRepository, AccountStatus, DomainEvent};
use teledesk_event_bus::EventBus;
use time::OffsetDateTime;

use crate::AppError;

/// 账号管理服务。授权流程本身在阶段 2 由 Telegram Adapter 驱动。
pub struct AccountService {
    accounts: Arc<dyn AccountRepository>,
    events: Arc<EventBus>,
}

impl AccountService {
    /// 创建服务。
    #[must_use]
    pub fn new(accounts: Arc<dyn AccountRepository>, events: Arc<EventBus>) -> Self {
        Self { accounts, events }
    }

    /// 列出全部账号。
    pub async fn list(&self) -> Result<Vec<Account>, AppError> {
        Ok(self.accounts.list().await?)
    }

    /// 读取单个账号。
    pub async fn get(&self, account_id: AccountId) -> Result<Account, AppError> {
        self.accounts
            .find(account_id)
            .await?
            .ok_or(AppError::AccountNotFound(account_id))
    }

    /// 新增或更新账号，并广播授权状态。
    pub async fn upsert(&self, account: &Account) -> Result<(), AppError> {
        self.accounts.save(account).await?;
        self.events
            .publish_domain_event(DomainEvent::AccountAuthorization {
                account_id: account.id,
                status: account.status,
            })?;
        Ok(())
    }

    /// 更新账号状态并广播事件。
    pub async fn set_status(
        &self,
        account_id: AccountId,
        status: AccountStatus,
    ) -> Result<Account, AppError> {
        let mut account = self.get(account_id).await?;
        account.status = status;
        account.updated_at = OffsetDateTime::now_utc();
        self.accounts.save(&account).await?;
        self.events
            .publish_domain_event(DomainEvent::AccountAuthorization { account_id, status })?;
        Ok(account)
    }

    /// 删除账号。
    pub async fn remove(&self, account_id: AccountId) -> Result<bool, AppError> {
        Ok(self.accounts.delete(account_id).await?)
    }
}
