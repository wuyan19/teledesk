//! 规则服务测试：校验、自己消息过滤、动作失败记录与执行历史。

use std::sync::Arc;

use teledesk_application::{MessageService, RuleService};
use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Action, ChatId, Condition,
    ExecutionStatus, Message, MessageId, MessageKind, Trigger, UserId,
};
use teledesk_event_bus::EventBus;
use teledesk_storage::SqliteStorage;
use teledesk_telegram_adapter::TelegramClientRegistry;
use time::OffsetDateTime;

async fn storage() -> SqliteStorage {
    let storage = SqliteStorage::connect_in_memory()
        .await
        .expect("内存数据库应可打开");
    storage.migrate().await.expect("迁移应成功");
    storage
}

fn account(telegram_user_id: Option<i64>) -> Account {
    let now = OffsetDateTime::now_utc();
    Account {
        id: AccountId::new(),
        telegram_user_id,
        phone: "+10000000001".to_owned(),
        display_name: "测试账号".to_owned(),
        username: None,
        status: AccountStatus::Online,
        authorized: true,
        created_at: now,
        updated_at: now,
    }
}

fn message(account_id: AccountId, sender_id: i64, text: &str) -> Message {
    Message::new(
        MessageId(7),
        ChatId(-100),
        account_id,
        Some(UserId(sender_id)),
        MessageKind::Text,
        Some(text.to_owned()),
        OffsetDateTime::now_utc(),
    )
}

fn service(storage: &SqliteStorage) -> RuleService {
    let events = Arc::new(EventBus::new(16));
    let clients = Arc::new(TelegramClientRegistry::new());
    let messages = Arc::new(MessageService::new(
        Arc::new(storage.messages()),
        Arc::clone(&clients),
        Arc::clone(&events),
    ));
    RuleService::new(
        Arc::new(storage.rules()),
        Arc::new(storage.accounts()),
        messages,
        clients,
        events,
    )
}

async fn save_account(storage: &SqliteStorage, account: &Account) {
    storage
        .accounts()
        .save(account)
        .await
        .expect("保存账号应成功");
}

#[tokio::test]
async fn rejects_invalid_rule_definitions() {
    let storage = storage().await;
    let account = account(Some(99));
    save_account(&storage, &account).await;
    let service = service(&storage);

    let error = service
        .create(
            account.id,
            "  ".to_owned(),
            Trigger::MessageReceived { chat_ids: vec![] },
            Vec::new(),
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect_err("空名称应被拒绝");
    assert!(error.to_string().contains("规则名称"), "{error}");

    let error = service
        .create(
            account.id,
            "无动作".to_owned(),
            Trigger::MessageReceived { chat_ids: vec![] },
            Vec::new(),
            Vec::new(),
        )
        .await
        .expect_err("空动作应被拒绝");
    assert!(error.to_string().contains("至少需要一个动作"), "{error}");

    let error = service
        .create(
            account.id,
            "空关键词".to_owned(),
            Trigger::MessageReceived { chat_ids: vec![] },
            vec![Condition::KeywordAny { keywords: vec![] }],
            vec![Action::SendText {
                chat_id: ChatId(-200),
                text: "hi".to_owned(),
            }],
        )
        .await
        .expect_err("空关键词条件应被拒绝");
    assert!(error.to_string().contains("关键词"), "{error}");

    let error = service
        .create(
            account.id,
            "零间隔".to_owned(),
            Trigger::Timer {
                interval_seconds: 0,
            },
            Vec::new(),
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect_err("零间隔定时触发应被拒绝");
    assert!(error.to_string().contains("间隔"), "{error}");
}

#[tokio::test]
async fn own_outgoing_message_never_triggers_rules() {
    let storage = storage().await;
    let account = account(Some(42));
    save_account(&storage, &account).await;
    let service = service(&storage);
    let rule = service
        .create(
            account.id,
            "全部消息".to_owned(),
            Trigger::MessageReceived {
                chat_ids: vec![ChatId(-100)],
            },
            Vec::new(),
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect("创建规则应成功");

    let executions = service
        .execute_message(&message(account.id, 42, "自己发出的消息"))
        .await
        .expect("执行应完成");
    assert!(executions.is_empty(), "自己发出的消息不应命中规则");
    assert!(
        service
            .executions(Some(rule.id), 10)
            .await
            .expect("读取执行记录应成功")
            .is_empty(),
        "不应写入执行记录"
    );
}

#[tokio::test]
async fn non_matching_message_is_ignored() {
    let storage = storage().await;
    let account = account(Some(42));
    save_account(&storage, &account).await;
    let service = service(&storage);
    let rule = service
        .create(
            account.id,
            "公告转发".to_owned(),
            Trigger::MessageReceived { chat_ids: vec![] },
            vec![Condition::KeywordAny {
                keywords: vec!["公告".to_owned()],
            }],
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect("创建规则应成功");

    let executions = service
        .execute_message(&message(account.id, 7, "普通聊天"))
        .await
        .expect("执行应完成");
    assert!(executions.is_empty(), "未命中关键词不应产生执行记录");
    assert!(
        service
            .executions(Some(rule.id), 10)
            .await
            .expect("读取执行记录应成功")
            .is_empty()
    );
}

#[tokio::test]
async fn records_failure_when_account_has_no_client() {
    let storage = storage().await;
    let account = account(Some(42));
    save_account(&storage, &account).await;
    let service = service(&storage);
    let rule = service
        .create(
            account.id,
            "全部转发".to_owned(),
            Trigger::MessageReceived { chat_ids: vec![] },
            Vec::new(),
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect("创建规则应成功");

    let executions = service
        .execute_message(&message(account.id, 7, "公告"))
        .await
        .expect("执行应完成");

    assert_eq!(executions.len(), 1);
    assert_eq!(executions[0].status, ExecutionStatus::Failed);
    assert_eq!(executions[0].rule_id, rule.id);
    assert!(
        executions[0]
            .error
            .as_deref()
            .is_some_and(|error| error.contains("账号未连接")),
        "应记录动作失败原因: {:?}",
        executions[0].error
    );

    let stored = service
        .executions(Some(rule.id), 10)
        .await
        .expect("读取执行记录应成功");
    assert_eq!(stored.len(), 1, "执行记录应持久化");
    assert_eq!(stored[0].id, executions[0].id);
    assert_eq!(stored[0].status, ExecutionStatus::Failed);
    assert_eq!(stored[0].error, executions[0].error);
    assert_eq!(stored[0].detail, executions[0].detail);
}

#[tokio::test]
async fn timer_rules_only_support_send_text_without_conditions() {
    let storage = storage().await;
    let account = account(Some(42));
    save_account(&storage, &account).await;
    let service = service(&storage);

    let error = service
        .create(
            account.id,
            "带条件".to_owned(),
            Trigger::Timer {
                interval_seconds: 60,
            },
            vec![Condition::KeywordAny {
                keywords: vec!["公告".to_owned()],
            }],
            vec![Action::SendText {
                chat_id: ChatId(-200),
                text: "hello".to_owned(),
            }],
        )
        .await
        .expect_err("定时触发不应接受消息条件");
    assert!(error.to_string().contains("消息条件"), "{error}");

    let error = service
        .create(
            account.id,
            "转发动作".to_owned(),
            Trigger::Timer {
                interval_seconds: 60,
            },
            Vec::new(),
            vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
        )
        .await
        .expect_err("定时触发不应接受转发动作");
    assert!(error.to_string().contains("发送文本"), "{error}");

    let rule = service
        .create(
            account.id,
            "定时发送".to_owned(),
            Trigger::Timer {
                interval_seconds: 60,
            },
            Vec::new(),
            vec![Action::SendText {
                chat_id: ChatId(-200),
                text: "hello".to_owned(),
            }],
        )
        .await
        .expect("定时发送规则应可创建");
    assert_eq!(
        rule.trigger,
        Trigger::Timer {
            interval_seconds: 60
        }
    );
}
