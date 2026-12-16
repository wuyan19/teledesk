//! 仓储层的 SQLite 集成测试：验证迁移可用、往返转换正确。

use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Action, AutomationRule, Chat, ChatId,
    ChatKind, ChatRepository, Condition, DomainEvent, EventEnvelope, EventFilter, EventRepository,
    ExecutionStatus, ForwardFilters, ForwardLog, ForwardMapping, ForwardRepository, ForwardStatus,
    ForwardStrategy, MappingId, MappingStatus, Message, MessageId, MessageKind, MessageMedia,
    MessageRepository, RuleExecution, RuleId, RuleRepository, SettingsRepository, Trigger,
};
use teledesk_storage::SqliteStorage;
use time::{Duration, OffsetDateTime};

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
async fn chat_detail_and_message_media_roundtrip() {
    let storage = storage().await;
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");

    let now = now();
    let chat = Chat {
        id: ChatId(-1_001_234_567_890),
        account_id: account.id,
        kind: ChatKind::Channel,
        raw_kind: "chatTypeSupergroup".to_owned(),
        title: "技术频道".to_owned(),
        username: Some("tech".to_owned()),
        unread_count: 3,
        pinned: true,
        archived: false,
        description: Some("频道简介".to_owned()),
        member_count: Some(1234),
        updated_at: now,
    };
    storage.chats().upsert(&chat).await.expect("写入会话应成功");
    let loaded = storage
        .chats()
        .find(account.id, chat.id)
        .await
        .expect("读取会话应成功")
        .expect("会话应存在");
    assert_eq!(loaded, chat);

    let message = Message {
        id: MessageId(7),
        chat_id: chat.id,
        account_id: account.id,
        sender_id: None,
        kind: MessageKind::Photo,
        text: Some("照片说明".to_owned()),
        entities: Vec::new(),
        media: Some(MessageMedia {
            file_id: Some(11),
            thumbnail_file_id: Some(12),
            file_name: None,
            mime_type: Some("image/jpeg".to_owned()),
            size: Some(2048),
            duration_seconds: None,
            width: Some(800),
            height: Some(600),
            title: None,
            performer: None,
            emoji: None,
        }),
        media_album_id: 55,
        sent_at: now,
    };
    storage
        .messages()
        .append(&message)
        .await
        .expect("写入消息应成功");

    let loaded = storage
        .messages()
        .list_by_chat(account.id, chat.id, 10)
        .await
        .expect("读取消息应成功");
    assert_eq!(loaded, vec![message]);

    assert_eq!(
        storage
            .messages()
            .search_account(account.id, "照片", 10)
            .await
            .expect("跨会话搜索应成功")
            .len(),
        1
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
        attempt: 1,
        media_album_id: 0,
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
    assert_eq!(logs[0].attempt, 1);
    assert!(
        repository
            .has_delivered(mapping.id, MessageId(1), ChatId(-200))
            .await
            .expect("去重查询应成功")
    );
    assert!(
        !repository
            .has_delivered(mapping.id, MessageId(2), ChatId(-200))
            .await
            .expect("去重查询应成功")
    );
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

#[tokio::test]
async fn event_filters_count_and_prune() {
    let storage = storage().await;
    let repository = storage.events();
    let base = now();
    let account_id = AccountId::new();
    let events = [
        EventEnvelope {
            event_id: uuid::Uuid::new_v4(),
            event_type: "system.error".to_owned(),
            version: 1,
            timestamp: base,
            account_id: Some(account_id),
            payload: serde_json::json!({"message": "network down"}),
        },
        EventEnvelope {
            event_id: uuid::Uuid::new_v4(),
            event_type: "forward.failed".to_owned(),
            version: 1,
            timestamp: base - Duration::hours(1),
            account_id: None,
            payload: serde_json::json!({"reason": "rate limit"}),
        },
        EventEnvelope {
            event_id: uuid::Uuid::new_v4(),
            event_type: "message.new".to_owned(),
            version: 1,
            timestamp: base - Duration::hours(2),
            account_id: Some(AccountId::new()),
            payload: serde_json::json!({"message": {"text": "hello"}}),
        },
        EventEnvelope {
            event_id: uuid::Uuid::new_v4(),
            event_type: "system.error".to_owned(),
            version: 1,
            timestamp: base - Duration::days(4),
            account_id: None,
            payload: serde_json::json!({"message": "old error"}),
        },
    ];
    for event in &events {
        repository.append(event).await.expect("写入事件应成功");
    }

    let filtered = EventFilter {
        event_types: vec!["system.error".to_owned(), "forward.failed".to_owned()],
        keyword: Some("limit".to_owned()),
        since: Some(base - Duration::hours(3)),
        limit: 10,
        ..EventFilter::default()
    };
    let found = repository.query(&filtered).await.expect("查询事件应成功");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].event_type, "forward.failed");
    assert_eq!(
        repository.count(&filtered).await.expect("统计事件应成功"),
        1
    );

    let by_account = EventFilter {
        account_id: Some(account_id),
        ..EventFilter::default()
    };
    let found = repository.query(&by_account).await.expect("查询事件应成功");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].event_id, events[0].event_id);

    let like = EventFilter {
        keyword: Some("100%".to_owned()),
        ..EventFilter::default()
    };
    assert_eq!(
        repository.count(&like).await.expect("统计事件应成功"),
        0,
        "LIKE 通配符应按字面量匹配"
    );

    let removed = repository
        .prune(base - Duration::days(1))
        .await
        .expect("清理事件应成功");
    assert_eq!(removed, 1);
    assert_eq!(repository.list(10).await.expect("读取事件应成功").len(), 3);
}

fn rule(account_id: AccountId) -> AutomationRule {
    let now = now();
    AutomationRule {
        id: RuleId::new(),
        account_id,
        name: "关键词转发".to_owned(),
        enabled: true,
        trigger: Trigger::MessageReceived {
            chat_ids: vec![ChatId(-100)],
        },
        conditions: vec![Condition::KeywordAny {
            keywords: vec!["公告".to_owned()],
        }],
        actions: vec![Action::ForwardTo {
            chat_ids: vec![ChatId(-200)],
        }],
        created_at: now,
        updated_at: now,
    }
}

#[tokio::test]
async fn rule_and_execution_roundtrip() {
    let storage = storage().await;
    let repository = storage.rules();
    let account = account();
    let rule = rule(account.id);

    repository.save(&rule).await.expect("保存规则应成功");
    assert_eq!(
        repository.list(account.id).await.expect("列出规则应成功"),
        vec![rule.clone()]
    );
    assert!(
        repository
            .list(AccountId::new())
            .await
            .expect("列出规则应成功")
            .is_empty(),
        "规则按账号隔离"
    );
    let loaded = repository
        .find(rule.id)
        .await
        .expect("查询规则应成功")
        .expect("规则应存在");
    assert_eq!(loaded, rule);

    let execution = RuleExecution {
        id: uuid::Uuid::new_v4(),
        rule_id: rule.id,
        rule_name: rule.name.clone(),
        account_id: account.id,
        chat_id: ChatId(-100),
        message_id: MessageId(7),
        status: ExecutionStatus::Failed,
        detail: "转发 → #-200".to_owned(),
        error: Some("账号未连接".to_owned()),
        triggered_at: now(),
    };
    repository
        .append_execution(&execution)
        .await
        .expect("写入执行记录应成功");

    assert_eq!(
        repository
            .list_executions(Some(rule.id), 10)
            .await
            .expect("读取执行记录应成功"),
        vec![execution.clone()]
    );
    assert_eq!(
        repository
            .list_executions(None, 10)
            .await
            .expect("读取全部执行记录应成功"),
        vec![execution]
    );

    assert!(repository.delete(rule.id).await.expect("删除规则应成功"));
    assert!(
        repository
            .find(rule.id)
            .await
            .expect("查询规则应成功")
            .is_none()
    );
}
