//! 应用服务错误。

use teledesk_domain::{AccountId, DomainError, MappingId, RuleId, TaskId, UserId};
use teledesk_telegram_adapter::TelegramError;
use thiserror::Error;

/// 应用层错误。对外统一转换，不把底层 SDK 类型暴露给前端。
#[derive(Debug, Error)]
pub enum AppError {
    /// 领域错误。
    #[error(transparent)]
    Domain(#[from] DomainError),
    /// Telegram 集成层错误。
    #[error(transparent)]
    Telegram(#[from] TelegramError),
    /// 账号未建立连接。
    #[error("账号未连接: {0}")]
    AccountNotConnected(AccountId),
    /// 账号不存在。
    #[error("账号不存在: {0}")]
    AccountNotFound(AccountId),
    /// 该手机号已登录，不能重复授权。
    #[error("该手机号已登录，无需重复授权: {0}")]
    AccountAlreadyAuthorized(AccountId),
    /// 联系人不存在。
    #[error("联系人不存在: {0}")]
    ContactNotFound(UserId),
    /// 无法生成媒体预览。
    #[error("无法生成媒体预览: {0}")]
    MediaPreview(String),
    /// 转发映射不存在。
    #[error("转发映射不存在: {0}")]
    MappingNotFound(MappingId),
    /// 自动化规则不存在。
    #[error("自动化规则不存在: {0}")]
    RuleNotFound(RuleId),
    /// 定时任务不存在。
    #[error("定时任务不存在: {0}")]
    TaskNotFound(TaskId),
    /// 定时任务执行失败。
    #[error("定时任务执行失败: {0}")]
    TaskExecution(String),
    /// 日志文件操作失败。
    #[error("日志操作失败: {0}")]
    Log(String),
    /// 未配置 Telegram API 参数。
    #[error("未配置 Telegram API ID / API Hash，无法登录")]
    TelegramNotConfigured,
    /// 账号会话不存在或已结束。
    #[error("账号会话不存在或已结束: {0}")]
    SessionNotFound(AccountId),
}
