//! 运行统计测试：聚合账号、会话、消息、转发、规则、任务与错误事件。

use std::sync::Arc;

use teledesk_application::{EventService, StatsService};
use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Action, AutomationRule, Chat, ChatId,
    ChatKind, ChatRepository, DomainEvent, ForwardLog, ForwardMapping, ForwardRepository,
    ForwardStatus, ForwardStrategy, MappingId, MappingStatus, Message, MessageId,
    MessageRepository, RuleId, RuleRepository, Trigger,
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

#[tokio::test]
async fn overview_aggregates_recent_activity_and_errors() {
    let storage = storage().await;
    let now = OffsetDateTime::now_utc();
    let account = Account {
        id: AccountId::new(),
        telegram_user_id: Some(42),
        phone: "+10000000001".to_owned(),
        display_name: "测试账号".to_owned(),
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
    let chat = Chat {
        id: ChatId(-100),
        account_id: account.id,
        kind: ChatKind::Channel,
        raw_kind: "chatTypeSupergroup".to_owned(),
        title: "测试频道".to_owned(),
        username: None,
        unread_count: 0,
        pinned: false,
        archived: false,
        description: None,
        member_count: None,
        updated_at: now,
    };
    storage.chats().upsert(&chat).await.expect("写入会话应成功");
    let message = Message::new(
        MessageId(1),
        chat.id,
        account.id,
        Some(teledesk_domain::UserId(7)),
        teledesk_domain::MessageKind::Text,
        Some("hello".to_owned()),
        now,
    );
    storage
        .messages()
        .append(&message)
        .await
        .expect("写入消息应成功");

    let mapping = ForwardMapping {
        id: MappingId::new(),
        account_id: account.id,
        source_chat_id: chat.id,
        target_chat_ids: vec![ChatId(-200)],
        status: MappingStatus::Enabled,
        strategy: ForwardStrategy::Native,
        filters: Default::default(),
        created_at: now,
        updated_at: now,
    };
    storage
        .forward()
        .save_mapping(&mapping)
        .await
        .expect("保存映射应成功");
    storage
        .forward()
        .append_log(&ForwardLog {
            id: uuid::Uuid::new_v4(),
            mapping_id: mapping.id,
            account_id: account.id,
            source_chat_id: chat.id,
            message_id: message.id,
            media_album_id: 0,
            target_chat_id: ChatId(-200),
            status: ForwardStatus::Succeeded,
            attempt: 1,
            error: None,
            attempted_at: now,
        })
        .await
        .expect("写入转发记录应成功");

    let rule = AutomationRule {
        id: RuleId::new(),
        account_id: account.id,
        name: "测试规则".to_owned(),
        enabled: true,
        trigger: Trigger::MessageReceived { chat_ids: vec![] },
        conditions: Vec::new(),
        actions: vec![Action::SendText {
            chat_id: ChatId(-200),
            text: "hello".to_owned(),
        }],
        created_at: now,
        updated_at: now,
    };
    storage.rules().save(&rule).await.expect("保存规则应成功");

    let events = Arc::new(EventService::new(Arc::new(storage.events()), 7));
    events
        .record(
            &DomainEvent::SystemError {
                source: "test".to_owned(),
                message: "连接中断".to_owned(),
            }
            .into_envelope()
            .expect("事件应可序列化"),
        )
        .await
        .expect("写入事件应成功");

    let service = StatsService::new(
        Arc::new(storage.accounts()),
        Arc::new(storage.chats()),
        Arc::new(storage.messages()),
        Arc::new(storage.forward()),
        Arc::new(storage.rules()),
        Arc::new(storage.tasks()),
        events,
    );
    let overview = service.overview().await.expect("统计应成功");

    assert_eq!(overview.accounts_total, 1);
    assert_eq!(overview.accounts_online, 1);
    assert_eq!(overview.chats_total, 1);
    assert_eq!(overview.channels_total, 1);
    assert_eq!(overview.groups_total, 0);
    assert_eq!(overview.messages_recent, 1);
    assert_eq!(overview.forwards_recent.succeeded, 1);
    assert!((overview.forward_success_rate - 1.0).abs() < f64::EPSILON);
    assert_eq!(overview.rules_total, 1);
    assert_eq!(overview.tasks_total, 0);
    assert_eq!(overview.errors_recent, 1);
    assert_eq!(overview.recent_errors.len(), 1);
    assert_eq!(overview.recent_errors[0].event_type, "system.error");
}
