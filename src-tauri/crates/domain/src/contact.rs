//! 联系人领域模型。

use serde::{Deserialize, Serialize};

use crate::{AccountId, UserId};

/// Telegram 联系人及其本地备注、标签。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    /// 所属账号。
    pub account_id: AccountId,
    /// Telegram 用户标识。
    pub user_id: UserId,
    /// 名。
    pub first_name: String,
    /// 姓。
    pub last_name: Option<String>,
    /// 公开用户名。
    pub username: Option<String>,
    /// 电话号码，遵循 Telegram 权限限制。
    pub phone: Option<String>,
    /// 本地备注。
    pub note: Option<String>,
    /// 本地标签，仅属于本应用。
    pub local_tags: Vec<String>,
}
