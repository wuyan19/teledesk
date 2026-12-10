//! 仓储层的 SQLite 集成测试：验证迁移可用、往返转换正确。

use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, ChatId, DomainEvent, EventRepository,
    ForwardFilters, ForwardLog, ForwardMapping, ForwardRepository, ForwardStatus, ForwardStrategy,
    MappingId, MappingStatus, MessageId, SettingsRepository,
};
use teledesk_storage::SqliteStorage;
use time::OffsetDateTime;

async fn storage() -> SqliteStorage {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");
    storage
}

/// 数据库时间精度为毫秒，测试数据统一截断到毫秒后再比较。
fn now() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    let millis = now.unix_timestamp_nanos() / 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(millis * 1_000_000).expect("时间应合法")
}

fn account() -> Account {
    let now = now();
    Account {
        id: AccountId::new(),
        telegram_user_id: None,
        phone: "+10000000001".to_owned(),
        display_name: "测试账号".to_owned(),
        username: None,
        status: AccountStatus::Offline,
        authorized: false,
        created_at: now,
        updated_at: now,
    }
}

#[tokio::test]
async fn account_roundtrip() {
    let storage = storage().await;
    let repository = storage.accounts();
    let account = account();

    repository.save(&account).await.expect("保存账号应成功");
    let loaded = repository
        .find(account.id)
        .await
        .expect("查询账号应成功")
        .expect("账号应存在");
    assert_eq!(loaded, account);
    assert_eq!(repository.list().await.expect("列出账号应成功").len(), 1);

    assert!(repository.delete(account.id).await.expect("删除账号应成功"));
    assert!(
        repository
            .find(account.id)
            .await
            .expect("查询应成功")
            .is_none()
    );
}

#[tokio::test]
async fn forward_mapping_and_log_roundtrip() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");

    let now = now();
    let mapping = ForwardMapping {
        id: MappingId::new(),
        account_id: account.id,
        source_chat_id: ChatId(-100),
        target_chat_ids: vec![ChatId(-200)],
        status: MappingStatus::Enabled,
        strategy: ForwardStrategy::Native,
        filters: ForwardFilters {
            message_kinds: vec![teledesk_domain::MessageKind::Text],
            keywords: vec!["促销".to_owned()],
            ..ForwardFilters::default()
        },
        created_at: now,
        updated_at: now,
    };
    let repository = storage.forward();
    repository
        .save_mapping(&mapping)
        .await
        .expect("保存映射应成功");

    let loaded = repository
        .find_mapping(mapping.id)
        .await
        .expect("查询映射应成功")
        .expect("映射应存在");
    assert_eq!(loaded, mapping);
    assert_eq!(
        repository
            .list_mappings(account.id)
            .await
            .expect("列出映射应成功")
            .len(),
        1
    );

    let log = ForwardLog {
        id: uuid::Uuid::new_v4(),
        mapping_id: mapping.id,
        account_id: account.id,
        source_chat_id: ChatId(-100),
        message_id: MessageId(1),
        target_chat_id: ChatId(-200),
        status: ForwardStatus::Succeeded,
        error: None,
        attempted_at: now,
    };
    repository
        .append_log(&log)
        .await
        .expect("写入转发记录应成功");
    let logs = repository
        .list_logs(mapping.id, 10)
        .await
        .expect("列出转发记录应成功");
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].status, ForwardStatus::Succeeded);
}

#[tokio::test]
async fn settings_roundtrip() {
    let storage = storage().await;
    let repository = storage.settings();

    assert!(
        repository
            .get("theme")
            .await
            .expect("读取配置应成功")
            .is_none()
    );
    repository
        .put("theme", "dark")
        .await
        .expect("写入配置应成功");
    assert_eq!(
        repository.get("theme").await.expect("读取配置应成功"),
        Some("dark".to_owned())
    );
    assert_eq!(repository.all().await.expect("读取全部配置应成功").len(), 1);
}

#[tokio::test]
async fn event_roundtrip() {
    let storage = storage().await;
    let repository = storage.events();
    let mut envelope = DomainEvent::SystemStatus { ready: true }
        .into_envelope()
        .expect("事件应可序列化");
    envelope.timestamp = now();

    repository.append(&envelope).await.expect("写入事件应成功");
    let events = repository.list(10).await.expect("读取事件应成功");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, "system.status");
    assert_eq!(events[0], envelope);
}
