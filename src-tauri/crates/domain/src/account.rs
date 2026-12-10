//! 账号领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AccountId;

/// 一个 Telegram 用户账号。
///
/// 每个账号拥有独立的 TDLib Client 和独立数据目录（架构 4.1、9）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// 本地账号标识。
    pub id: AccountId,
    /// 登录成功后的 Telegram 用户 ID。
    pub telegram_user_id: Option<i64>,
    /// 登录手机号，仅用于本地识别。
    pub phone: String,
    /// 展示名称。
    pub display_name: String,
    /// Telegram 用户名。
    pub username: Option<String>,
    /// 当前连接与授权状态。
    pub status: AccountStatus,
    /// 是否已获得 Telegram 授权。
    pub authorized: bool,
    /// 创建时间。
    #[serde(with = "crate::timestamp")]
    pub created_at: OffsetDateTime,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 账号连接与授权状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    /// 未启动或已关闭。
    #[default]
    Offline,
    /// 正在连接 TDLib。
    Connecting,
    /// 等待手机号登录验证码。
    WaitingForCode,
    /// 等待二步验证密码。
    WaitingForPassword,
    /// 已在线。
    Online,
    /// 正在退出登录。
    LoggingOut,
    /// 连接或授权失败。
    Failed,
}
