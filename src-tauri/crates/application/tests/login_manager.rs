//! 登录管理器的配置守卫与恢复行为测试。

use std::path::PathBuf;
use std::sync::Arc;

use teledesk_application::{AppError, LoginManager, TelegramSettings};
use teledesk_domain::{Account, AccountId, AccountRepository, AccountStatus};
use teledesk_event_bus::EventBus;
use teledesk_storage::SqliteStorage;
use time::OffsetDateTime;

fn manager(storage: &SqliteStorage, api_id: i32, api_hash: &str) -> LoginManager {
    LoginManager::new(
        Arc::new(storage.accounts()),
        Arc::new(storage.chats()),
        Arc::new(storage.messages()),
        Arc::new(EventBus::new(8)),
        TelegramSettings {
            api_id,
            api_hash: api_hash.to_owned(),
            tdlib_root: PathBuf::from("unused"),
        },
    )
}

#[tokio::test]
async fn refuses_login_without_api_credentials() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");
    let manager = manager(&storage, 0, "");

    let result = manager.start("+10000000000").await;

    assert!(matches!(result, Err(AppError::TelegramNotConfigured)));
    assert!(
        storage
            .accounts()
            .list()
            .await
            .expect("列账号应成功")
            .is_empty(),
        "未配置时不应创建账号记录"
    );
}

#[tokio::test]
async fn restore_without_credentials_marks_accounts_offline() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let now = OffsetDateTime::now_utc();
    let account = Account {
        id: AccountId::new(),
        telegram_user_id: Some(7),
        phone: "+10000000001".to_owned(),
        display_name: "旧会话".to_owned(),
        username: None,
        status: AccountStatus::Online,
        authorized: true,
        created_at: now,
        updated_at: now,
    };
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");

    let manager = manager(&storage, 0, "");
    manager.restore_sessions().await;

    let restored = storage
        .accounts()
        .find(account.id)
        .await
        .expect("读取账号应成功")
        .expect("账号应存在");
    assert_eq!(restored.status, AccountStatus::Offline);
    assert!(restored.authorized, "缺少 API 凭据时不应清除授权标记");
}
