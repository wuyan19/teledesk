//! 联系人仓储实现。

use async_trait::async_trait;
use sqlx::SqlitePool;
use teledesk_domain::{AccountId, Contact, ContactRepository, DomainError, UserId};

use crate::convert::{from_json, storage_error, to_json, uuid_from_str};

const SELECT_BY_ACCOUNT: &str = "SELECT account_id, user_id, first_name, last_name, username, phone, \
     note, local_tags FROM contacts WHERE account_id = ? ORDER BY first_name ASC";
const SELECT_ONE: &str = "SELECT account_id, user_id, first_name, last_name, username, phone, note, \
     local_tags FROM contacts WHERE account_id = ? AND user_id = ?";
const UPSERT: &str = "INSERT INTO contacts (account_id, user_id, first_name, last_name, username, \
     phone, note, local_tags) VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
     ON CONFLICT(account_id, user_id) DO UPDATE SET first_name = excluded.first_name, \
     last_name = excluded.last_name, username = excluded.username, phone = excluded.phone, \
     note = excluded.note, local_tags = excluded.local_tags";

/// SQLite 联系人仓储。
#[derive(Debug, Clone)]
pub struct SqliteContactRepository {
    pool: SqlitePool,
}

impl SqliteContactRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ContactRow {
    account_id: String,
    user_id: i64,
    first_name: String,
    last_name: Option<String>,
    username: Option<String>,
    phone: Option<String>,
    note: Option<String>,
    local_tags: String,
}

impl TryFrom<ContactRow> for Contact {
    type Error = DomainError;

    fn try_from(row: ContactRow) -> Result<Self, Self::Error> {
        Ok(Self {
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            user_id: UserId(row.user_id),
            first_name: row.first_name,
            last_name: row.last_name,
            username: row.username,
            phone: row.phone,
            note: row.note,
            local_tags: from_json::<Vec<String>>(&row.local_tags)?,
        })
    }
}

#[async_trait]
impl ContactRepository for SqliteContactRepository {
    async fn list_by_account(&self, account_id: AccountId) -> Result<Vec<Contact>, DomainError> {
        let rows = sqlx::query_as::<_, ContactRow>(SELECT_BY_ACCOUNT)
            .bind(account_id.0.to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(Contact::try_from).collect()
    }

    async fn find(
        &self,
        account_id: AccountId,
        user_id: UserId,
    ) -> Result<Option<Contact>, DomainError> {
        let row = sqlx::query_as::<_, ContactRow>(SELECT_ONE)
            .bind(account_id.0.to_string())
            .bind(user_id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        row.map(Contact::try_from).transpose()
    }

    async fn upsert(&self, contact: &Contact) -> Result<(), DomainError> {
        sqlx::query(UPSERT)
            .bind(contact.account_id.0.to_string())
            .bind(contact.user_id.0)
            .bind(&contact.first_name)
            .bind(&contact.last_name)
            .bind(&contact.username)
            .bind(&contact.phone)
            .bind(&contact.note)
            .bind(to_json(&contact.local_tags)?)
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn delete(&self, account_id: AccountId, user_id: UserId) -> Result<bool, DomainError> {
        let result = sqlx::query("DELETE FROM contacts WHERE account_id = ? AND user_id = ?")
            .bind(account_id.0.to_string())
            .bind(user_id.0)
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected() > 0)
    }
}
