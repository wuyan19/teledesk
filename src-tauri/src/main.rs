// 发布构建使用 Windows GUI 子系统，避免双击启动时带出控制台窗口；
// 调试构建仍保留控制台，便于查看日志。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Teledesk 桌面端入口。
//!
//! 启动顺序：配置 → 日志 → 应用装配（数据库/事件总线/服务）→ Tauri 窗口。
//! 关闭时执行应用级优雅关闭（调度器、Telegram 客户端、事件、数据库）。

mod commands;
mod events;

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use tauri::{Manager, RunEvent};
use teledesk_app_core::App;
use teledesk_infrastructure::config::AppConfig;
use teledesk_infrastructure::logging;
use teledesk_infrastructure::paths::AppPaths;

fn main() -> Result<()> {
    let paths = AppPaths::resolve().context("无法确定应用目录")?;
    paths.ensure().context("无法创建应用目录")?;

    let config_path = std::env::var_os("TELEDESK_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| paths.config_file());
    let mut config = AppConfig::load_or_create(&config_path)
        .with_context(|| format!("无法加载配置 {}", config_path.display()))?;
    config.apply_builtin_telegram();

    let logging_guard = logging::init(&config.logging, &paths).context("日志初始化失败")?;
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config = %config_path.display(),
        data = %paths.data_dir.display(),
        "Teledesk 启动"
    );

    let app = tauri::async_runtime::block_on(App::start(config, paths))?;

    let tauri_app = tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(app)
        .invoke_handler(tauri::generate_handler![
            commands::system::system_status,
            commands::system::app_settings,
            commands::accounts::list_accounts,
            commands::accounts::get_account,
            commands::accounts::account_login_start,
            commands::accounts::account_login_code,
            commands::accounts::account_login_password,
            commands::accounts::account_logout,
            commands::accounts::account_delete,
            commands::accounts::account_login_state,
            commands::accounts::account_resend_code,
            commands::chats::list_chats,
            commands::chats::list_messages,
            commands::chats::chat_sync,
            commands::chats::message_sync,
            commands::chats::message_send,
            commands::chats::chat_detail,
            commands::chats::message_search,
            commands::chats::media_thumbnail,
            commands::contacts::list_contacts,
            commands::contacts::contact_sync,
            commands::contacts::contact_search,
            commands::contacts::contact_update,
            commands::contacts::contact_delete,
            commands::forwarding::list_forward_mappings,
            commands::forwarding::forward_create,
            commands::forwarding::forward_update,
            commands::forwarding::forward_set_status,
            commands::forwarding::forward_delete,
            commands::forwarding::forward_logs,
            commands::rules::list_rules,
            commands::rules::rule_create,
            commands::rules::rule_update,
            commands::rules::rule_set_enabled,
            commands::rules::rule_delete,
            commands::rules::rule_executions,
            commands::tasks::list_tasks,
            commands::tasks::list_task_overview,
            commands::tasks::task_create,
            commands::tasks::task_update,
            commands::tasks::task_set_status,
            commands::tasks::task_delete,
            commands::tasks::task_run_now,
            commands::tasks::task_executions,
            commands::monitoring::list_events,
            commands::monitoring::list_logs,
            commands::monitoring::export_logs,
            commands::monitoring::stats_overview,
        ])
        .setup(|app| {
            events::spawn_bridge(app.handle().clone());
            tracing::info!("桌面窗口已创建");
            Ok(())
        })
        .build(tauri::generate_context!())?;

    tauri_app.run(|app, event| {
        if matches!(event, RunEvent::Exit) {
            let state = app.state::<App>();
            if let Err(error) = tauri::async_runtime::block_on(state.shutdown()) {
                tracing::warn!(%error, "应用关闭过程中出现错误");
            }
        }
    });

    drop(logging_guard);
    Ok(())
}
