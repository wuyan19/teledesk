//! 登录管理器的配置守卫与恢复行为测试。

use std::path::PathBuf;
use std::sync::Arc;

use teledesk_application::{AppError, LoginManager, TelegramSettings};
use teledesk_domain::{Account, AccountId, AccountRepository, AccountStatus};
use teledesk_event_bus::EventBus;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::TelegramClientRegistry;
use time::OffsetDateTime;

fn manager(storage: &SqliteStorage, api_id: i32, api_hash: &str) -> LoginManager {
    manager_with_root(storage, api_id, api_hash, PathBuf::from("unused"))
}

fn manager_with_root(
    storage: &SqliteStorage,
    api_id: i32,
    api_hash: &str,
    tdlib_root: PathBuf,
) -> LoginManager {
    LoginManager::new(
        Arc::new(storage.accounts()),
        Arc::new(storage.chats()),
        Arc::new(storage.messages()),
        Arc::new(TelegramClientRegistry::new()),
        Arc::new(EventBus::new(8)),
        TelegramSettings {
            api_id,
            api_hash: api_hash.to_owned(),
            tdlib_root,
            proxy: None,
        },
    )
}

fn account(phone: &str, authorized: bool, status: AccountStatus) -> Account {
    let now = OffsetDateTime::now_utc();
    Account {
        id: AccountId::new(),
        telegram_user_id: None,
        phone: phone.to_owned(),
        display_name: phone.to_owned(),
        username: None,
        status,
        authorized,
        created_at: now,
        updated_at: now,
    }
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
async fn forget_removes_account_record() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let stale = account("+10000000002", false, AccountStatus::Failed);
    storage
        .accounts()
        .save(&stale)
        .await
        .expect("保存账号应成功");

    let manager = manager(&storage, 0, "");

    assert!(
        manager.forget(stale.id).await.expect("删除应成功"),
        "首次删除应移除记录"
    );
    assert!(
        storage
            .accounts()
            .find(stale.id)
            .await
            .expect("读取账号应成功")
            .is_none(),
        "删除后不应再查到账号"
    );
    assert!(
        !manager.forget(stale.id).await.expect("重复删除应成功"),
        "重复删除应返回 false 而不报错"
    );
}

#[tokio::test]
async fn start_replaces_stale_unauthorized_account() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let stale = account("+10000000003", false, AccountStatus::Failed);
    storage
        .accounts()
        .save(&stale)
        .await
        .expect("保存账号应成功");

    let root =
        std::env::temp_dir().join(format!("teledesk-login-test-{}-stale", std::process::id()));
    let manager = manager_with_root(&storage, 1, "hash", root.clone());

    // 关键点：残留记录必须先被清掉，否则保存新记录会撞手机号唯一索引。
    // 本机没有 TDLib 动态库时 start 会在建会话阶段失败，有库时会真正拉起客户端，
    // 两种情况都不应该留下同号码的未授权残留。
    if let Ok(created) = manager.start("+10000000003").await {
        assert_ne!(created.id, stale.id, "应替换残留记录而不是复用旧标识");
        manager
            .forget(created.id)
            .await
            .expect("清理测试账号应成功");
    }

    let remaining = storage.accounts().list().await.expect("列账号应成功");
    assert!(
        remaining.iter().all(|item| item.phone != "+10000000003"),
        "同一号码的未授权残留记录应被清理"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn start_treats_differently_formatted_phone_as_same_account() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let stale = account("+8613800000000", false, AccountStatus::Failed);
    storage
        .accounts()
        .save(&stale)
        .await
        .expect("保存账号应成功");

    let root =
        std::env::temp_dir().join(format!("teledesk-login-test-{}-format", std::process::id()));
    let manager = manager_with_root(&storage, 1, "hash", root.clone());

    // 换一种写法输入同一号码，应被识别为同一个账号而不是新记录。
    if let Ok(created) = manager.start("138-0000-0000").await {
        assert_eq!(created.phone, "+8613800000000", "入库前应归一化为 E.164");
        assert_ne!(created.id, stale.id, "应替换残留记录而不是复用旧标识");
        manager
            .forget(created.id)
            .await
            .expect("清理测试账号应成功");
    }

    let remaining = storage.accounts().list().await.expect("列账号应成功");
    assert!(
        remaining.iter().all(|item| item.phone != "+8613800000000"),
        "不同写法的同号码不应留下第二条记录"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn rejects_phone_without_country_code() {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");

    let manager = manager(&storage, 1, "hash");
    let error = manager
        .start("12345")
        .await
        .expect_err("缺国家码的号码应被拒绝");

    assert!(
        matches!(
            error,
            AppError::Domain(teledesk_domain::DomainError::Validation(_))
        ),
        "应返回校验错误，实际为 {error:?}"
    );
    assert!(
        storage
            .accounts()
            .list()
            .await
            .expect("列账号应成功")
            .is_empty(),
        "校验失败不应创建账号记录"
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
