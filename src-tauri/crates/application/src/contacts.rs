//! 联系人用例：从 Telegram 同步资料，本地维护备注与标签。

use std::sync::Arc;

use teledesk_domain::{AccountId, Contact, ContactRepository, UserId};
use teledesk_telegram_adapter::TelegramClientRegistry;

use crate::AppError;

/// 联系人管理服务。
pub struct ContactService {
    contacts: Arc<dyn ContactRepository>,
    clients: Arc<TelegramClientRegistry>,
}

impl ContactService {
    /// 创建服务。
    #[must_use]
    pub fn new(contacts: Arc<dyn ContactRepository>, clients: Arc<TelegramClientRegistry>) -> Self {
        Self { contacts, clients }
    }

    /// 列出本地联系人。
    pub async fn list(&self, account_id: AccountId) -> Result<Vec<Contact>, AppError> {
        Ok(self.contacts.list_by_account(account_id).await?)
    }

    /// 从 Telegram 拉取联系人并合并本地备注、标签。
    ///
    /// 同步只覆盖 Telegram 侧资料（姓名、用户名、电话），本地字段在合并时保留。
    pub async fn sync(&self, account_id: AccountId, limit: u32) -> Result<Vec<Contact>, AppError> {
        let client = self
            .clients
            .get(account_id)
            .ok_or(AppError::AccountNotConnected(account_id))?;
        let remote = client.get_contacts(limit).await?;
        let existing = self.contacts.list_by_account(account_id).await?;

        for contact in remote {
            let local = existing
                .iter()
                .find(|candidate| candidate.user_id == contact.user_id);
            let merged = Contact {
                note: local.and_then(|candidate| candidate.note.clone()),
                local_tags: local
                    .map(|candidate| candidate.local_tags.clone())
                    .unwrap_or_default(),
                ..contact
            };
            self.contacts.upsert(&merged).await?;
        }

        Ok(self.contacts.list_by_account(account_id).await?)
    }

    /// 更新本地备注与标签。
    pub async fn update_local(
        &self,
        account_id: AccountId,
        user_id: UserId,
        note: Option<String>,
        tags: Vec<String>,
    ) -> Result<Contact, AppError> {
        let mut contact = self
            .contacts
            .find(account_id, user_id)
            .await?
            .ok_or(AppError::ContactNotFound(user_id))?;

        contact.note = note
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        contact.local_tags = normalize_tags(tags);
        self.contacts.upsert(&contact).await?;
        Ok(contact)
    }

    /// 删除本地联系人记录（不影响 Telegram 侧联系人）。
    pub async fn remove(&self, account_id: AccountId, user_id: UserId) -> Result<bool, AppError> {
        Ok(self.contacts.delete(account_id, user_id).await?)
    }

    /// 在本地联系人中按姓名、用户名、电话与备注过滤。
    pub async fn search(
        &self,
        account_id: AccountId,
        keyword: &str,
    ) -> Result<Vec<Contact>, AppError> {
        let keyword = keyword.trim().to_lowercase();
        if keyword.is_empty() {
            return self.list(account_id).await;
        }

        let contacts = self.contacts.list_by_account(account_id).await?;
        Ok(contacts
            .into_iter()
            .filter(|contact| {
                let mut haystack = format!(
                    "{} {} {} {}",
                    contact.first_name,
                    contact.last_name.as_deref().unwrap_or_default(),
                    contact.username.as_deref().unwrap_or_default(),
                    contact.phone.as_deref().unwrap_or_default()
                );
                if let Some(note) = &contact.note {
                    haystack.push(' ');
                    haystack.push_str(note);
                }
                haystack.push(' ');
                haystack.push_str(&contact.local_tags.join(" "));
                haystack.to_lowercase().contains(&keyword)
            })
            .collect())
    }
}

/// 标签去空白、去重并保持输入顺序。
fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut normalized = Vec::with_capacity(tags.len());
    for tag in tags {
        let tag = tag.trim().to_owned();
        if tag.is_empty() || normalized.contains(&tag) {
            continue;
        }
        normalized.push(tag);
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_tags_and_removes_duplicates() {
        let tags = normalize_tags(vec![
            " 客户 ".to_owned(),
            String::new(),
            "客户".to_owned(),
            "重点".to_owned(),
            "重点".to_owned(),
        ]);

        assert_eq!(tags, vec!["客户".to_owned(), "重点".to_owned()]);
    }
}
