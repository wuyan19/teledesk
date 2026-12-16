//! 系统状态与设置命令。

use serde::Serialize;
use tauri::State;

use teledesk_app_core::App;
use teledesk_telegram_adapter::TDLIB_VERSION;

use crate::commands::CommandError;

/// 系统运行状态，供 Dashboard 展示。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    /// 应用版本。
    pub version: String,
    /// 是否已完成装配。
    pub ready: bool,
    /// 已登记账号数量。
    pub accounts: usize,
    /// 已连接 Telegram 客户端数量。
    pub connected_clients: usize,
    /// 事件队列容量。
    pub event_capacity: usize,
    /// 业务数据库路径。
    pub database_path: String,
    /// 应用数据目录。
    pub data_dir: String,
    /// TDLib 版本。
    pub tdlib_version: String,
}

/// 读取系统运行状态。
#[tauri::command]
pub async fn system_status(app: State<'_, App>) -> Result<SystemStatus, CommandError> {
    let accounts = app.context().services.accounts.list().await?;
    let connected_clients = accounts
        .iter()
        .filter(|account| account.status == teledesk_domain::AccountStatus::Online)
        .count();
    let context = app.context();

    Ok(SystemStatus {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        ready: true,
        accounts: accounts.len(),
        connected_clients,
        event_capacity: context.events.capacity(),
        database_path: context
            .config
            .database_file(&context.paths)
            .display()
            .to_string(),
        data_dir: context.paths.data_dir.display().to_string(),
        tdlib_version: TDLIB_VERSION.to_owned(),
    })
}

/// 设置页展示的只读应用信息。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// 应用版本。
    pub version: String,
    /// 是否已配置 Telegram API ID / Hash。
    pub telegram_configured: bool,
    /// 当前生效的代理（含来源说明）；`None` 表示直连。
    pub proxy: Option<String>,
    /// 业务数据库路径。
    pub database_path: String,
    /// 应用数据目录。
    pub data_dir: String,
    /// 日志目录。
    pub log_dir: String,
    /// TDLib 原生库说明。
    pub tdlib_library: String,
    /// TDLib 版本。
    pub tdlib_version: String,
    /// 系统事件保留天数。
    pub event_retention_days: u32,
}

/// 读取只读应用设置。
#[tauri::command]
pub fn app_settings(app: State<'_, App>) -> AppSettings {
    let context = app.context();

    AppSettings {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        telegram_configured: context.config.telegram.api_id != 0
            && !context.config.telegram.api_hash.is_empty(),
        proxy: teledesk_infrastructure::proxy::resolve(context.config.proxy.as_ref())
            .map(|proxy| proxy.describe()),
        database_path: context
            .config
            .database_file(&context.paths)
            .display()
            .to_string(),
        data_dir: context.paths.data_dir.display().to_string(),
        log_dir: context
            .config
            .log_directory(&context.paths)
            .display()
            .to_string(),
        tdlib_library: "tdjson.dll（随应用分发）".to_owned(),
        tdlib_version: TDLIB_VERSION.to_owned(),
        event_retention_days: context.config.events.retention_days.max(1),
    }
}
