//! 定时任务测试：定时规则托管、状态同步、手动任务校验、失败记录与重试。

use std::sync::Arc;

use teledesk_application::{MessageService, TaskService};
use teledesk_domain::{
    Account, AccountId, AccountRepository, AccountStatus, Action, AutomationRule, ChatId,
    ExecutionStatus, RuleId, RuleRepository, TaskSchedule, TaskStatus, TaskType, Trigger,
};
use teledesk_event_bus::EventBus;
use teledesk_scheduler::TokioScheduler;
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

fn account() -> Account {
    let now = OffsetDateTime::now_utc();
    let id = AccountId::new();
    let suffix = id.0.as_u128() % 10_000_000_000;
    Account {
        id,
        telegram_user_id: Some(42),
        phone: format!("+1{suffix:010}"),
        display_name: "测试账号".to_owned(),
        username: None,
        status: AccountStatus::Online,
        authorized: true,
        created_at: now,
        updated_at: now,
    }
}

fn rule(account_id: AccountId, trigger: Trigger, actions: Vec<Action>) -> AutomationRule {
    let now = OffsetDateTime::now_utc();
    AutomationRule {
        id: RuleId::new(),
        account_id,
        name: "定时发送".to_owned(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        actions,
        created_at: now,
        updated_at: now,
    }
}

fn service(storage: &SqliteStorage) -> TaskService {
    let events = Arc::new(EventBus::new(16));
    let clients = Arc::new(TelegramClientRegistry::new());
    let messages = Arc::new(MessageService::new(
        Arc::new(storage.messages()),
        Arc::clone(&clients),
        Arc::clone(&events),
    ));
    TaskService::new(
        Arc::new(storage.tasks()),
        Arc::new(storage.rules()),
        Arc::new(storage.accounts()),
        messages,
        Arc::new(TokioScheduler::new()),
        events,
    )
}

async fn save_account_and_rule(
    storage: &SqliteStorage,
    trigger: Trigger,
    actions: Vec<Action>,
) -> (Account, AutomationRule) {
    let account = account();
    storage
        .accounts()
        .save(&account)
        .await
        .expect("保存账号应成功");
    let rule = rule(account.id, trigger, actions);
    storage.rules().save(&rule).await.expect("保存规则应成功");
    (account, rule)
}

#[tokio::test]
async fn reconciles_timer_rules_into_managed_tasks() {
    let storage = storage().await;
    let (account, rule) = save_account_and_rule(
        &storage,
        Trigger::Timer {
            interval_seconds: 30,
        },
        vec![Action::SendText {
            chat_id: ChatId(-100),
            text: "hello".to_owned(),
        }],
    )
    .await;
    let service = service(&storage);

    service.reconcile().await.expect("核对定时规则应成功");
    let tasks = service.list().await.expect("应能列出任务");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].name, rule.name);
    assert_eq!(
        tasks[0].task_type,
        TaskType::AutomationRule { rule_id: rule.id }
    );
    assert_eq!(tasks[0].schedule, TaskSchedule::Every { seconds: 30 });
    assert_eq!(tasks[0].status, TaskStatus::Enabled);
    assert!(tasks[0].next_run_at.is_some());

    let overview = service.overview().await.expect("应能读取任务视图");
    assert_eq!(overview.len(), 1);
    assert_eq!(overview[0].account_id, Some(account.id));
    assert_eq!(overview[0].rule_name.as_deref(), Some(rule.name.as_str()));
    assert!(overview[0].managed);

    let mut paused = rule.clone();
    paused.enabled = false;
    storage.rules().save(&paused).await.expect("停用规则应成功");
    service.reconcile().await.expect("核对定时规则应成功");
    let task = service.get(tasks[0].id).await.expect("应能读取任务");
    assert_eq!(task.status, TaskStatus::Paused);
    assert!(task.next_run_at.is_none());

    let mut enabled = paused;
    enabled.enabled = true;
    storage
        .rules()
        .save(&enabled)
        .await
        .expect("启用规则应成功");
    service.reconcile().await.expect("核对定时规则应成功");
    let task = service.get(tasks[0].id).await.expect("应能读取任务");
    assert_eq!(task.status, TaskStatus::Enabled);
    assert!(task.next_run_at.is_some());

    storage
        .rules()
        .delete(rule.id)
        .await
        .expect("删除规则应成功");
    service.reconcile().await.expect("核对定时规则应成功");
    assert!(service.list().await.expect("应能列出任务").is_empty());
}

#[tokio::test]
async fn manual_tasks_require_send_text_and_record_failures() {
    let storage = storage().await;
    let (_, send_rule) = save_account_and_rule(
        &storage,
        Trigger::MessageReceived { chat_ids: vec![] },
        vec![Action::SendText {
            chat_id: ChatId(-100),
            text: "hello".to_owned(),
        }],
    )
    .await;
    let service = service(&storage);

    let task = service
        .create(
            send_rule.id,
            "每小时发送".to_owned(),
            TaskSchedule::Every { seconds: 3600 },
        )
        .await
        .expect("发送文本规则应可创建任务");
    assert!(!service.overview().await.expect("应能读取任务视图")[0].managed);
    let duplicate = service
        .create(
            send_rule.id,
            "重复".to_owned(),
            TaskSchedule::Every { seconds: 60 },
        )
        .await
        .expect_err("同一规则不能重复创建任务");
    assert!(
        duplicate.to_string().contains("已有定时任务"),
        "{duplicate}"
    );

    let error = service
        .run_now(task.id)
        .await
        .expect_err("账号未连接时任务应失败");
    assert!(error.to_string().contains("账号未连接"), "{error}");
    let executions = service
        .executions(task.id, 10)
        .await
        .expect("应能读取执行记录");
    assert_eq!(executions.len(), 1);
    assert_eq!(executions[0].status, ExecutionStatus::Failed);
    assert!(
        executions[0]
            .error
            .as_deref()
            .is_some_and(|message| message.contains("账号未连接"))
    );
    let still_enabled = service.get(task.id).await.expect("应能读取任务");
    assert_eq!(still_enabled.status, TaskStatus::Enabled);

    let mut disabled = send_rule.clone();
    disabled.enabled = false;
    storage
        .rules()
        .save(&disabled)
        .await
        .expect("停用规则应成功");
    service.reconcile().await.expect("核对定时规则应成功");
    assert_eq!(
        service.get(task.id).await.expect("应能读取任务").status,
        TaskStatus::Paused,
        "关联规则停用后手动任务应暂停"
    );
    let error = service
        .set_status(task.id, TaskStatus::Enabled)
        .await
        .expect_err("规则停用时不能启用任务");
    assert!(error.to_string().contains("规则已停用"), "{error}");
    disabled.enabled = true;
    storage
        .rules()
        .save(&disabled)
        .await
        .expect("启用规则应成功");

    let (_, forward_rule) = save_account_and_rule(
        &storage,
        Trigger::MessageReceived { chat_ids: vec![] },
        vec![Action::ForwardTo {
            chat_ids: vec![ChatId(-200)],
        }],
    )
    .await;
    let error = service
        .create(
            forward_rule.id,
            "转发".to_owned(),
            TaskSchedule::Every { seconds: 60 },
        )
        .await
        .expect_err("含转发动作的规则不能创建定时任务");
    assert!(error.to_string().contains("发送文本"), "{error}");
}

#[tokio::test]
async fn once_task_retries_and_marks_failed() {
    let storage = storage().await;
    let (_, rule) = save_account_and_rule(
        &storage,
        Trigger::MessageReceived { chat_ids: vec![] },
        vec![Action::SendText {
            chat_id: ChatId(-100),
            text: "hello".to_owned(),
        }],
    )
    .await;
    let service = service(&storage);
    let task = service
        .create(
            rule.id,
            "一次性发送".to_owned(),
            TaskSchedule::Once {
                at: OffsetDateTime::now_utc() + time::Duration::hours(1),
            },
        )
        .await
        .expect("一次性任务应可创建");

    service
        .run_now(task.id)
        .await
        .expect_err("账号未连接时一次性任务应失败");

    let task = service.get(task.id).await.expect("应能读取任务");
    assert_eq!(task.status, TaskStatus::Failed);
    assert!(task.next_run_at.is_none());
    let executions = service
        .executions(task.id, 10)
        .await
        .expect("应能读取执行记录");
    assert_eq!(executions.len(), 3, "一次性任务应尝试三次后标记失败");
    assert!(
        executions
            .iter()
            .all(|execution| execution.status == ExecutionStatus::Failed)
    );
}
