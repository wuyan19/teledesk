//! 登录管理器的配置守卫测试。

use std::path::PathBuf;
use std::sync::Arc;

use teledesk_application::{AppError, LoginManager, TelegramSettings};
use teledesk_domain::AccountRepository;
use teledesk_event_bus::EventBus;
use teledesk_storage::SqliteStorage;

#[tokio::test]
async fn refuses_login_without_api_credentials() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let manager = LoginManager::new(
        Arc::new(storage.accounts()),
        Arc::new(storage.chats()),
        Arc::new(storage.messages()),
        Arc::new(EventBus::new(8)),
        TelegramSettings {
            api_id: 0,
            api_hash: String::new(),
            tdlib_root: PathBuf::from("unused"),
        },
    );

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
