//! 账号仓储实现。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{Account, AccountId, AccountRepository, AccountStatus, DomainError};

use crate::convert::{from_bool, from_millis, storage_error, to_bool, to_millis, uuid_from_str};

const SELECT_ALL: &str = "SELECT id, telegram_user_id, phone, display_name, username, status, \
     authorized, created_at, updated_at FROM accounts ORDER BY created_at ASC";
const SELECT_ONE: &str = "SELECT id, telegram_user_id, phone, display_name, username, status, \
     authorized, created_at, updated_at FROM accounts WHERE id = ?";
const UPSERT: &str = "INSERT INTO accounts (id, telegram_user_id, phone, display_name, username, \
     status, authorized, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT(id) DO UPDATE SET telegram_user_id = excluded.telegram_user_id, \
     phone = excluded.phone, display_name = excluded.display_name, username = excluded.username, \
     status = excluded.status, authorized = excluded.authorized, updated_at = excluded.updated_at";

/// SQLite 账号仓储。
#[derive(Debug, Clone)]
pub struct SqliteAccountRepository {
    pool: SqlitePool,
}

impl SqliteAccountRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct AccountRow {
    id: String,
    telegram_user_id: Option<i64>,
    phone: String,
    display_name: String,
    username: Option<String>,
    status: String,
    authorized: i64,
    created_at: i64,
    updated_at: i64,
}

impl TryFrom<AccountRow> for Account {
    type Error = DomainError;

    fn try_from(row: AccountRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: AccountId(uuid_from_str(&row.id)?),
            telegram_user_id: row.telegram_user_id,
            phone: row.phone,
            display_name: row.display_name,
            username: row.username,
            status: account_status_from_str(&row.status)?,
            authorized: from_bool(row.authorized),
            created_at: from_millis(row.created_at)?,
            updated_at: from_millis(row.updated_at)?,
        })
    }
}

#[async_trait]
impl AccountRepository for SqliteAccountRepository {
    async fn list(&self) -> Result<Vec<Account>, DomainError> {
        let rows = sqlx::query_as::<_, AccountRow>(SELECT_ALL)
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Account::try_from).collect()
    }

    async fn find(&self, id: AccountId) -> Result<Option<Account>, DomainError> {
        let row = sqlx::query_as::<_, AccountRow>(SELECT_ONE)
            .bind(id.0.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(Account::try_from).transpose()
    }

    async fn save(&self, account: &Account) -> Result<(), DomainError> {
        sqlx::query(UPSERT)
            .bind(account.id.0.to_string())
            .bind(account.telegram_user_id)
            .bind(&account.phone)
            .bind(&account.display_name)
            .bind(&account.username)
            .bind(account_status_to_str(account.status))
            .bind(to_bool(account.authorized))
            .bind(to_millis(account.created_at))
            .bind(to_millis(account.updated_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn delete(&self, id: AccountId) -> Result<bool, DomainError> {
        let result = sqlx::query("DELETE FROM accounts WHERE id = ?")
            .bind(id.0.to_string())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected() > 0)
    }
}

fn account_status_to_str(status: AccountStatus) -> &'static str {
    match status {
        AccountStatus::Offline => "offline",
        AccountStatus::Connecting => "connecting",
        AccountStatus::WaitingForCode => "waiting_for_code",
        AccountStatus::WaitingForPassword => "waiting_for_password",
        AccountStatus::Online => "online",
        AccountStatus::LoggingOut => "logging_out",
        AccountStatus::Failed => "failed",
    }
}

fn account_status_from_str(value: &str) -> Result<AccountStatus, DomainError> {
    match value {
        "offline" => Ok(AccountStatus::Offline),
        "connecting" => Ok(AccountStatus::Connecting),
        "waiting_for_code" => Ok(AccountStatus::WaitingForCode),
        "waiting_for_password" => Ok(AccountStatus::WaitingForPassword),
        "online" => Ok(AccountStatus::Online),
        "logging_out" => Ok(AccountStatus::LoggingOut),
        "failed" => Ok(AccountStatus::Failed),
        other => Err(DomainError::Storage(format!("未知账号状态: {other}"))),
    }
}
