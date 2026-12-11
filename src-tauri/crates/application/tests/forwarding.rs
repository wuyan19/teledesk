//! 转发服务测试：映射校验、离线失败记录与持久化去重。

use std::sync::Arc;

use teledesk_application::ForwardService;
use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, ChatId, ForwardFilters, ForwardLog,
    ForwardRepository, ForwardStatus, ForwardStrategy, MappingStatus, Message, MessageId,
    MessageKind, UserId,
};
use teledesk_event_bus::EventBus;
use teledesk_forwarding::ForwardPlanner;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::TelegramClientRegistry;
use time::OffsetDateTime;
use uuid::Uuid;

async fn storage() -> SqliteStorage {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");
    storage
}

fn account() -> Account {
    let now = OffsetDateTime::now_utc();
    Account {
        id: AccountId::new(),
        telegram_user_id: Some(99),
        phone: "+10000000009".to_owned(),
        display_name: "测试账号".to_owned(),
        username: None,
        status: AccountStatus::Online,
        authorized: true,
        created_at: now,
        updated_at: now,
    }
}

fn message(account_id: AccountId, text: &str) -> Message {
    Message::new(
        MessageId(7),
        ChatId(-100),
        account_id,
        Some(UserId(42)),
        MessageKind::Text,
        Some(text.to_owned()),
        OffsetDateTime::now_utc(),
    )
}

fn album_message(
    account_id: AccountId,
    id: i64,
    album_id: i64,
    kind: MessageKind,
    text: &str,
) -> Message {
    let mut message = Message::new(
        MessageId(id),
        ChatId(-100),
        account_id,
        Some(UserId(42)),
        kind,
        Some(text.to_owned()),
        OffsetDateTime::now_utc(),
    );
    message.media_album_id = album_id;
    message
}

fn service(storage: &SqliteStorage) -> ForwardService {
    ForwardService::new(
        Arc::new(storage.forward()),
        Arc::new(ForwardPlanner::new()),
        Arc::new(TelegramClientRegistry::new()),
        Arc::new(EventBus::new(16)),
    )
}

#[tokio::test]
async fn records_failure_when_account_has_no_client() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);
    let mapping = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("创建映射应成功");
    assert_eq!(mapping.status, MappingStatus::Enabled);

    service
        .dispatch(&message(account.id, "hello"))
        .await
        .expect("调度应完成");

    let logs = service
        .list_logs(mapping.id, 10)
        .await
        .expect("读取日志应成功");
    assert_eq!(logs.len(), 1, "应记录一次失败尝试：{logs:?}");
    assert_eq!(logs[0].status, ForwardStatus::Failed);
    assert_eq!(logs[0].attempt, 1);
    assert_eq!(logs[0].error.as_deref(), Some("账号未连接"));
}

#[tokio::test]
async fn skips_target_with_successful_delivery() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);
    let mapping = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("创建映射应成功");

    storage
        .forward()
        .append_log(&ForwardLog {
            id: Uuid::new_v4(),
            mapping_id: mapping.id,
            account_id: account.id,
            source_chat_id: ChatId(-100),
            message_id: MessageId(7),
            target_chat_id: ChatId(-200),
            status: ForwardStatus::Succeeded,
            attempt: 1,
            media_album_id: 0,
            error: None,
            attempted_at: OffsetDateTime::now_utc(),
        })
        .await
        .expect("写入成功记录应成功");

    service
        .dispatch(&message(account.id, "hello"))
        .await
        .expect("调度应完成");

    let logs = service
        .list_logs(mapping.id, 10)
        .await
        .expect("读取日志应成功");
    assert_eq!(logs.len(), 2);
    assert!(
        logs.iter()
            .any(|log| log.status == ForwardStatus::Duplicate && log.attempt == 0),
        "应记录重复跳过：{logs:?}"
    );
}

#[tokio::test]
async fn rejects_invalid_mapping_and_updates_filters() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);

    let invalid = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-100)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await;
    assert!(invalid.is_err(), "目标等于源应被拒绝");

    let mapping = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Copy,
            ForwardFilters {
                keywords: vec!["促销".to_owned()],
                ..ForwardFilters::default()
            },
        )
        .await
        .expect("创建映射应成功");

    let updated = service
        .update_mapping(
            mapping.id,
            ChatId(-100),
            vec![ChatId(-200), ChatId(-300)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("更新映射应成功");
    assert_eq!(updated.target_chat_ids.len(), 2);
    assert_eq!(updated.strategy, ForwardStrategy::Native);
    assert!(updated.filters.keywords.is_empty());
    // SQLite 只保存毫秒精度，比较前截断。
    let created_millis = mapping.created_at.unix_timestamp_nanos() / 1_000_000 * 1_000_000;
    assert_eq!(
        updated.created_at,
        OffsetDateTime::from_unix_timestamp_nanos(created_millis).expect("时间应合法")
    );

    let paused = service
        .set_status(mapping.id, MappingStatus::Paused)
        .await
        .expect("暂停映射应成功");
    assert_eq!(paused.status, MappingStatus::Paused);

    assert!(
        service
            .delete_mapping(mapping.id)
            .await
            .expect("删除映射应成功")
    );
}

#[tokio::test]
async fn rejects_cyclic_mapping_graph() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);

    service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("正向映射应成功");

    let reverse = service
        .create_mapping(
            account.id,
            ChatId(-200),
            vec![ChatId(-100)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await;
    assert!(reverse.is_err(), "直接环路应被拒绝");

    service
        .create_mapping(
            account.id,
            ChatId(-200),
            vec![ChatId(-300)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("链式映射应成功");
    let closing = service
        .create_mapping(
            account.id,
            ChatId(-300),
            vec![ChatId(-100)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await;
    assert!(closing.is_err(), "多跳环路应被拒绝");

    service
        .create_mapping(
            account.id,
            ChatId(-400),
            vec![ChatId(-100)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("汇聚映射不构成环路，应允许");
}

#[tokio::test]
async fn dispatches_album_once_and_dedupes_by_album() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);
    let mapping = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("创建映射应成功");

    let photo = album_message(account.id, 10, 88, MessageKind::Photo, "相册说明");
    let video = album_message(account.id, 11, 88, MessageKind::Video, "");
    service
        .dispatch_album(&[photo, video])
        .await
        .expect("相册调度应完成");

    let logs = service
        .list_logs(mapping.id, 10)
        .await
        .expect("读取日志应成功");
    assert_eq!(logs.len(), 1, "相册应只记录一次投递：{logs:?}");
    assert_eq!(logs[0].message_id, MessageId(10));
    assert_eq!(logs[0].media_album_id, 88);

    // 模拟相册已经成功投递；晚到的同组消息不应再次转发。
    storage
        .forward()
        .append_log(&ForwardLog {
            id: Uuid::new_v4(),
            mapping_id: mapping.id,
            account_id: account.id,
            source_chat_id: ChatId(-100),
            message_id: MessageId(10),
            media_album_id: 88,
            target_chat_id: ChatId(-200),
            status: ForwardStatus::Succeeded,
            attempt: 1,
            error: None,
            attempted_at: OffsetDateTime::now_utc(),
        })
        .await
        .expect("写入相册成功记录应成功");

    let late = album_message(account.id, 12, 88, MessageKind::Photo, "");
    service
        .dispatch_album(&[late])
        .await
        .expect("晚到消息调度应完成");

    let logs = service
        .list_logs(mapping.id, 10)
        .await
        .expect("读取日志应成功");
    assert!(
        logs.iter()
            .any(|log| log.status == ForwardStatus::Duplicate && log.media_album_id == 88),
        "应按相册识别重复：{logs:?}"
    );
}

#[tokio::test]
async fn does_not_forward_when_mapping_is_paused() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let service = service(&storage);
    let mapping = service
        .create_mapping(
            account.id,
            ChatId(-100),
            vec![ChatId(-200)],
            ForwardStrategy::Native,
            ForwardFilters::default(),
        )
        .await
        .expect("创建映射应成功");
    service
        .set_status(mapping.id, MappingStatus::Paused)
        .await
        .expect("暂停映射应成功");

    service
        .dispatch(&message(account.id, "hello"))
        .await
        .expect("调度应完成");

    assert!(
        service
            .list_logs(mapping.id, 10)
            .await
            .expect("读取日志应成功")
            .is_empty(),
        "暂停的映射不应产生日志"
    );
}
