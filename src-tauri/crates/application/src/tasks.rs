//! 定时任务用例：任务维护、规则定时调度、执行、重试与执行记录。
//!
//! 调度器只负责时间与任务生命周期，任务执行仍由应用层完成。定时触发的自动化
//! 规则会在核对时自动生成/更新一条托管任务，任务状态随规则启停同步；非定时
//! 规则也可以手动创建任务，按计划发送规则里的固定文本动作。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use async_trait::async_trait;
use teledesk_domain::{
    AccountRepository, Action, AutomationRule, DomainError, DomainEvent, ExecutionStatus, RuleId,
    RuleRepository, ScheduledTask, TaskExecution, TaskId, TaskOverview, TaskRepository,
    TaskSchedule, TaskStatus, TaskType, Trigger,
};
use teledesk_event_bus::EventBus;
use teledesk_scheduler::{JobResult, ScheduledJob, TokioScheduler};
use time::{Duration as TimeDuration, OffsetDateTime};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{AppError, MessageService};

/// 一次性任务失败时的最大尝试次数。
const MAX_TASK_ATTEMPTS: u32 = 3;
/// 一次性任务重试间隔的基础值。
const RETRY_DELAY: StdDuration = StdDuration::from_millis(600);
/// 任务名称最大长度（字符）。
const MAX_NAME_LENGTH: usize = 120;
/// 周期任务最大间隔（秒），避免离谱的调度周期。
const MAX_INTERVAL_SECONDS: u64 = 366 * 24 * 60 * 60;

/// 定时任务服务。
pub struct TaskService {
    tasks: Arc<dyn TaskRepository>,
    rules: Arc<dyn RuleRepository>,
    accounts: Arc<dyn AccountRepository>,
    runtime: Arc<TaskRuntime>,
    scheduler: Arc<TokioScheduler>,
    /// 串行化任务变更与规则核对，避免并发重复创建任务或覆盖调度。
    mutation: Mutex<()>,
}

impl TaskService {
    /// 创建服务。
    #[must_use]
    pub fn new(
        tasks: Arc<dyn TaskRepository>,
        rules: Arc<dyn RuleRepository>,
        accounts: Arc<dyn AccountRepository>,
        messages: Arc<MessageService>,
        scheduler: Arc<TokioScheduler>,
        events: Arc<EventBus>,
    ) -> Self {
        let runtime = Arc::new(TaskRuntime {
            tasks: Arc::clone(&tasks),
            rules: Arc::clone(&rules),
            messages,
            events,
        });
        Self {
            tasks,
            rules,
            accounts,
            runtime,
            scheduler,
            mutation: Mutex::new(()),
        }
    }

    /// 列出全部任务。
    pub async fn list(&self) -> Result<Vec<ScheduledTask>, AppError> {
        Ok(self.tasks.list().await?)
    }

    /// 读取任务。
    pub async fn get(&self, task_id: TaskId) -> Result<ScheduledTask, AppError> {
        self.tasks
            .find(task_id)
            .await?
            .ok_or(AppError::TaskNotFound(task_id))
    }

    /// 读取任务视图，附带关联账号、规则名称与托管标记。
    pub async fn overview(&self) -> Result<Vec<TaskOverview>, AppError> {
        let tasks = self.tasks.list().await?;
        let rules = self.rules_by_id().await?;
        let mut views = Vec::with_capacity(tasks.len());
        for task in tasks {
            let rule = match &task.task_type {
                TaskType::AutomationRule { rule_id } => rules.get(rule_id),
                TaskType::ForwardMapping { .. } => None,
            };
            views.push(TaskOverview {
                task,
                account_id: rule.map(|rule| rule.account_id),
                rule_name: rule.map(|rule| rule.name.clone()),
                managed: rule.is_some_and(|rule| matches!(rule.trigger, Trigger::Timer { .. })),
            });
        }
        Ok(views)
    }

    /// 读取任务的最近执行记录。
    pub async fn executions(
        &self,
        task_id: TaskId,
        limit: u32,
    ) -> Result<Vec<TaskExecution>, AppError> {
        Ok(self
            .tasks
            .list_executions(task_id, limit.clamp(1, 500))
            .await?)
    }

    /// 立即执行一次任务（不改变周期任务的调度状态）。
    ///
    /// 供界面上的「立即执行」与排障使用；任务失败仍会写入执行记录。
    pub async fn run_now(&self, task_id: TaskId) -> Result<(), AppError> {
        let task = self.get(task_id).await?;
        match task.schedule {
            TaskSchedule::Once { .. } => self.runtime.execute_once(task_id).await,
            TaskSchedule::Every { .. } => self.runtime.execute_repeating(task_id).await,
        }
    }

    /// 为规则创建定时任务。
    pub async fn create(
        &self,
        rule_id: RuleId,
        name: String,
        schedule: TaskSchedule,
    ) -> Result<ScheduledTask, AppError> {
        let _guard = self.mutation.lock().await;
        let rule = self
            .rules
            .find(rule_id)
            .await?
            .ok_or(AppError::RuleNotFound(rule_id))?;
        if !rule.enabled {
            return Err(validation("关联规则已停用，不能创建定时任务"));
        }
        ensure_send_text_only(&rule)?;
        if self
            .tasks
            .list()
            .await?
            .iter()
            .any(|task| matches!(task.task_type, TaskType::AutomationRule { rule_id: id } if id == rule_id))
        {
            return Err(DomainError::Conflict("该规则已有定时任务".to_owned()).into());
        }

        let now = OffsetDateTime::now_utc();
        validate_name(&name)?;
        validate_schedule(&schedule, now)?;
        let task = ScheduledTask {
            id: TaskId::new(),
            name: name.trim().to_owned(),
            task_type: TaskType::AutomationRule { rule_id },
            schedule: schedule.clone(),
            status: TaskStatus::Enabled,
            last_run_at: None,
            next_run_at: Some(next_run_at(&schedule, now)),
            created_at: now,
            updated_at: now,
        };
        self.tasks.save(&task).await?;
        if let Err(error) = self.schedule_task(&task).await {
            let _ = self.tasks.delete(task.id).await;
            return Err(error);
        }
        Ok(task)
    }

    /// 更新手动任务的名称与调度时间。
    pub async fn update(
        &self,
        task_id: TaskId,
        name: String,
        schedule: TaskSchedule,
    ) -> Result<ScheduledTask, AppError> {
        let _guard = self.mutation.lock().await;
        let mut task = self.get(task_id).await?;
        self.ensure_manual(&task).await?;
        validate_name(&name)?;
        let now = OffsetDateTime::now_utc();
        validate_schedule(&schedule, now)?;
        task.name = name.trim().to_owned();
        task.schedule = schedule;
        task.updated_at = now;
        if task.status == TaskStatus::Enabled {
            task.next_run_at = Some(next_run_at(&task.schedule, now));
        } else if task.status == TaskStatus::Paused {
            task.next_run_at = None;
        }
        self.tasks.save(&task).await?;
        if task.status == TaskStatus::Enabled {
            self.schedule_task(&task).await?;
        } else {
            self.scheduler.cancel(task.id);
        }
        Ok(task)
    }

    /// 启用、暂停或重新启用终止任务。
    ///
    /// 托管任务由定时规则管理，不能在这里单独改变状态。
    pub async fn set_status(
        &self,
        task_id: TaskId,
        status: TaskStatus,
    ) -> Result<ScheduledTask, AppError> {
        if !matches!(status, TaskStatus::Enabled | TaskStatus::Paused) {
            return Err(validation("任务状态只能设置为启用或暂停"));
        }
        let _guard = self.mutation.lock().await;
        let mut task = self.get(task_id).await?;
        self.ensure_manual(&task).await?;
        let now = OffsetDateTime::now_utc();
        if task.status == status {
            return Ok(task);
        }
        if status == TaskStatus::Enabled
            && let TaskType::AutomationRule { rule_id } = task.task_type
            && let Some(rule) = self.rules.find(rule_id).await?
            && !rule.enabled
        {
            return Err(validation("关联规则已停用，不能启用任务"));
        }
        task.status = status;
        task.updated_at = now;
        if status == TaskStatus::Enabled {
            task.next_run_at = Some(next_run_at_after_enable(&task.schedule, now));
            self.tasks.save(&task).await?;
            self.schedule_task(&task).await?;
        } else {
            task.next_run_at = None;
            self.tasks.save(&task).await?;
            self.scheduler.cancel(task.id);
        }
        Ok(task)
    }

    /// 删除手动任务。
    pub async fn delete(&self, task_id: TaskId) -> Result<bool, AppError> {
        let _guard = self.mutation.lock().await;
        let Some(task) = self.tasks.find(task_id).await? else {
            return Ok(false);
        };
        self.ensure_manual(&task).await?;
        self.scheduler.cancel(task_id);
        Ok(self.tasks.delete(task_id).await?)
    }

    /// 启动恢复：同步定时规则任务，并恢复所有启用任务的运行时调度。
    pub async fn restore(&self) -> Result<(), AppError> {
        let _guard = self.mutation.lock().await;
        self.reconcile_locked().await?;
        let tasks = self.tasks.list().await?;
        for mut task in tasks
            .into_iter()
            .filter(|task| task.status == TaskStatus::Enabled)
        {
            if let TaskSchedule::Every { seconds } = task.schedule
                && task.next_run_at.is_none()
            {
                let now = OffsetDateTime::now_utc();
                task.next_run_at = Some(now + TimeDuration::seconds(seconds_i64(seconds)?));
                task.updated_at = now;
                self.tasks.save(&task).await?;
            }
            self.schedule_task(&task).await?;
        }
        tracing::info!("定时任务调度已恢复");
        Ok(())
    }

    /// 把定时触发的自动化规则同步为托管任务，并清理关联规则已删除的任务。
    ///
    /// 周期任务的状态始终跟随规则启停；非定时规则下的手动任务不受影响。
    pub async fn reconcile(&self) -> Result<(), AppError> {
        let _guard = self.mutation.lock().await;
        self.reconcile_locked().await
    }

    async fn reconcile_locked(&self) -> Result<(), AppError> {
        let rules = self.rules_by_id().await?;
        let tasks = self.tasks.list().await?;

        for task in &tasks {
            if let TaskType::AutomationRule { rule_id } = &task.task_type
                && !rules.contains_key(rule_id)
            {
                self.tasks.delete(task.id).await?;
                self.scheduler.cancel(task.id);
                tracing::info!(task_id = %task.id, "关联规则已删除，移除定时任务");
            }
        }

        for task in &tasks {
            if let TaskType::AutomationRule { rule_id } = &task.task_type
                && let Some(rule) = rules.get(rule_id)
                && !matches!(rule.trigger, Trigger::Timer { .. })
                && !rule.enabled
                && task.status == TaskStatus::Enabled
            {
                let mut paused = task.clone();
                paused.status = TaskStatus::Paused;
                paused.next_run_at = None;
                paused.updated_at = OffsetDateTime::now_utc();
                self.tasks.save(&paused).await?;
                self.scheduler.cancel(paused.id);
            }
        }

        let now = OffsetDateTime::now_utc();
        for rule in rules.values() {
            let Trigger::Timer { interval_seconds } = &rule.trigger else {
                continue;
            };
            if *interval_seconds == 0 || *interval_seconds > MAX_INTERVAL_SECONDS {
                tracing::warn!(
                    rule_id = %rule.id,
                    interval_seconds,
                    "定时规则间隔不合法，跳过托管"
                );
                continue;
            }
            let schedule = TaskSchedule::Every {
                seconds: *interval_seconds,
            };
            let desired_status = if rule.enabled {
                TaskStatus::Enabled
            } else {
                TaskStatus::Paused
            };
            let existing = tasks.iter().find(|task| {
                matches!(task.task_type, TaskType::AutomationRule { rule_id } if rule_id == rule.id)
            });

            if let Some(existing) = existing {
                let schedule_changed = existing.schedule != schedule;
                let status_changed = existing.status != desired_status;
                let name_changed = existing.name != rule.name;
                if !schedule_changed && !status_changed && !name_changed {
                    continue;
                }
                let mut task = existing.clone();
                task.name.clone_from(&rule.name);
                task.schedule = schedule.clone();
                task.status = desired_status;
                task.updated_at = now;
                if desired_status == TaskStatus::Enabled {
                    if schedule_changed || status_changed {
                        task.next_run_at =
                            Some(now + TimeDuration::seconds(seconds_i64(*interval_seconds)?));
                    }
                } else {
                    task.next_run_at = None;
                }
                self.tasks.save(&task).await?;
                if desired_status == TaskStatus::Enabled {
                    if schedule_changed || status_changed {
                        self.schedule_task(&task).await?;
                    }
                } else if existing.status == TaskStatus::Enabled {
                    self.scheduler.cancel(task.id);
                }
            } else {
                let task = ScheduledTask {
                    id: TaskId::new(),
                    name: rule.name.clone(),
                    task_type: TaskType::AutomationRule { rule_id: rule.id },
                    schedule: schedule.clone(),
                    status: desired_status,
                    last_run_at: None,
                    next_run_at: (desired_status == TaskStatus::Enabled).then(|| {
                        now + TimeDuration::seconds(
                            seconds_i64(*interval_seconds).unwrap_or(i64::MAX),
                        )
                    }),
                    created_at: now,
                    updated_at: now,
                };
                self.tasks.save(&task).await?;
                if task.status == TaskStatus::Enabled {
                    self.schedule_task(&task).await?;
                }
                tracing::info!(rule_id = %rule.id, task_id = %task.id, "已为定时规则创建托管任务");
            }
        }
        Ok(())
    }

    /// 任务是否由定时规则托管。
    async fn ensure_manual(&self, task: &ScheduledTask) -> Result<(), AppError> {
        if let TaskType::AutomationRule { rule_id } = task.task_type
            && let Some(rule) = self.rules.find(rule_id).await?
            && matches!(rule.trigger, Trigger::Timer { .. })
        {
            return Err(validation(
                "该任务由定时规则托管，请在自动化规则中启停或修改触发间隔",
            ));
        }
        Ok(())
    }

    async fn rules_by_id(&self) -> Result<HashMap<RuleId, AutomationRule>, AppError> {
        let mut rules = HashMap::new();
        for account in self.accounts.list().await? {
            for rule in self.rules.list(account.id).await? {
                rules.insert(rule.id, rule);
            }
        }
        Ok(rules)
    }

    async fn schedule_task(&self, task: &ScheduledTask) -> Result<(), AppError> {
        let job: Arc<dyn ScheduledJob> = Arc::new(TaskJob {
            runtime: Arc::clone(&self.runtime),
            task_id: task.id,
            once: matches!(task.schedule, TaskSchedule::Once { .. }),
        });
        let now = OffsetDateTime::now_utc();
        match &task.schedule {
            TaskSchedule::Once { at } => {
                let target = task.next_run_at.unwrap_or(*at);
                self.scheduler
                    .spawn_once_after(task.id, delay_until(target, now), job)
                    .map_err(|error| AppError::TaskExecution(error.to_string()))?;
            }
            TaskSchedule::Every { seconds } => {
                if *seconds == 0 {
                    return Err(validation("调度周期必须大于 0"));
                }
                let seconds = seconds_i64(*seconds)?;
                let period = StdDuration::from_secs(
                    u64::try_from(seconds).map_err(|_| validation("调度周期超出范围"))?,
                );
                let target = task
                    .next_run_at
                    .unwrap_or_else(|| now + TimeDuration::seconds(seconds));
                self.scheduler
                    .spawn_interval_after(task.id, delay_until(target, now), period, job)
                    .map_err(|error| AppError::TaskExecution(error.to_string()))?;
            }
        }
        Ok(())
    }
}

/// 调度器任务适配：把任务执行失败转换成调度器错误，便于记录日志。
struct TaskJob {
    runtime: Arc<TaskRuntime>,
    task_id: TaskId,
    once: bool,
}

#[async_trait]
impl ScheduledJob for TaskJob {
    async fn run(&self) -> JobResult {
        let result = if self.once {
            self.runtime.execute_once(self.task_id).await
        } else {
            self.runtime.execute_repeating(self.task_id).await
        };
        result.map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { Box::new(error) })
    }
}

/// 任务执行运行时；不持有调度器，避免与调度器的任务句柄形成引用环。
struct TaskRuntime {
    tasks: Arc<dyn TaskRepository>,
    rules: Arc<dyn RuleRepository>,
    messages: Arc<MessageService>,
    events: Arc<EventBus>,
}

impl TaskRuntime {
    /// 执行一次性任务；失败时在同一作业内有限重试，最终状态为完成或失败。
    async fn execute_once(&self, task_id: TaskId) -> Result<(), AppError> {
        let Some(task) = self.tasks.find(task_id).await? else {
            return Err(AppError::TaskNotFound(task_id));
        };
        if task.status != TaskStatus::Enabled {
            return Ok(());
        }

        let mut last_error = None;
        for attempt in 1..=MAX_TASK_ATTEMPTS {
            let started_at = OffsetDateTime::now_utc();
            let (error, _detail) = self.attempt(&task).await;
            let finished_at = OffsetDateTime::now_utc();
            self.record(
                &task,
                started_at,
                finished_at,
                if error.is_some() {
                    ExecutionStatus::Failed
                } else {
                    ExecutionStatus::Succeeded
                },
                error.as_deref(),
            )
            .await;

            if let Some(reason) = error {
                last_error = Some(reason);
                if attempt < MAX_TASK_ATTEMPTS {
                    if let Some(current) = self.tasks.find(task_id).await?
                        && current.status != TaskStatus::Enabled
                    {
                        return Ok(());
                    }
                    tokio::time::sleep(RETRY_DELAY * attempt).await;
                }
                continue;
            }

            if let Some(mut current) = self.tasks.find(task_id).await?
                && current.status == TaskStatus::Enabled
            {
                current.status = TaskStatus::Completed;
                current.last_run_at = Some(started_at);
                current.next_run_at = None;
                current.updated_at = OffsetDateTime::now_utc();
                self.tasks.save(&current).await?;
            }
            return Ok(());
        }

        let reason = last_error.unwrap_or_else(|| "未知错误".to_owned());
        if let Some(mut current) = self.tasks.find(task_id).await?
            && current.status == TaskStatus::Enabled
        {
            current.status = TaskStatus::Failed;
            current.last_run_at = Some(OffsetDateTime::now_utc());
            current.next_run_at = None;
            current.updated_at = OffsetDateTime::now_utc();
            self.tasks.save(&current).await?;
        }
        self.publish_failed(&task, &reason);
        Err(AppError::TaskExecution(reason))
    }

    /// 执行周期任务的一次触发；失败在下次周期重试，任务保持启用。
    async fn execute_repeating(&self, task_id: TaskId) -> Result<(), AppError> {
        let Some(task) = self.tasks.find(task_id).await? else {
            return Ok(());
        };
        if task.status != TaskStatus::Enabled {
            return Ok(());
        }

        let started_at = OffsetDateTime::now_utc();
        let (error, _detail) = self.attempt(&task).await;
        let finished_at = OffsetDateTime::now_utc();
        self.record(
            &task,
            started_at,
            finished_at,
            if error.is_some() {
                ExecutionStatus::Failed
            } else {
                ExecutionStatus::Succeeded
            },
            error.as_deref(),
        )
        .await;

        if let Some(mut current) = self.tasks.find(task_id).await?
            && current.status == TaskStatus::Enabled
        {
            let next_run = match &current.schedule {
                TaskSchedule::Every { seconds } => {
                    Some(OffsetDateTime::now_utc() + TimeDuration::seconds(seconds_i64(*seconds)?))
                }
                TaskSchedule::Once { .. } => None,
            };
            current.last_run_at = Some(started_at);
            current.next_run_at = next_run;
            current.updated_at = finished_at;
            self.tasks.save(&current).await?;
        }

        match error {
            Some(reason) => {
                self.publish_failed(&task, &reason);
                Err(AppError::TaskExecution(reason))
            }
            None => Ok(()),
        }
    }

    /// 执行任务对应的动作，返回（错误、动作摘要）。
    async fn attempt(&self, task: &ScheduledTask) -> (Option<String>, String) {
        match &task.task_type {
            TaskType::AutomationRule { rule_id } => {
                let rule = match self.rules.find(*rule_id).await {
                    Ok(Some(rule)) => rule,
                    Ok(None) => return (Some("关联规则不存在".to_owned()), String::new()),
                    Err(error) => return (Some(error.to_string()), String::new()),
                };
                if !rule.enabled {
                    return (Some("关联规则已停用".to_owned()), String::new());
                }

                let mut details = Vec::new();
                let mut errors = Vec::new();
                for action in &rule.actions {
                    match action {
                        Action::SendText { chat_id, text } => {
                            match self
                                .messages
                                .send_text(rule.account_id, *chat_id, text)
                                .await
                            {
                                Ok(_) => details.push(format!("发送文本 → #{}", chat_id.0)),
                                Err(error) => {
                                    errors.push(format!("发送到 #{} 失败：{error}", chat_id.0));
                                }
                            }
                        }
                        Action::ForwardTo { .. } => {
                            errors.push("定时任务不支持转发动作".to_owned());
                        }
                    }
                }
                let error = (!errors.is_empty()).then(|| errors.join("；"));
                (error, details.join("；"))
            }
            TaskType::ForwardMapping { .. } => {
                (Some("定时转发映射任务暂不支持".to_owned()), String::new())
            }
        }
    }

    async fn record(
        &self,
        task: &ScheduledTask,
        started_at: OffsetDateTime,
        finished_at: OffsetDateTime,
        status: ExecutionStatus,
        error: Option<&str>,
    ) {
        let execution = TaskExecution {
            id: Uuid::new_v4(),
            task_id: task.id,
            started_at,
            finished_at: Some(finished_at),
            status,
            error: error.map(str::to_owned),
        };
        if let Err(error) = self.tasks.append_execution(&execution).await {
            tracing::warn!(%error, task_id = %task.id, "写入任务执行记录失败");
        }
    }

    fn publish_failed(&self, task: &ScheduledTask, reason: &str) {
        if let Err(error) = self.events.publish_domain_event(DomainEvent::TaskFailed {
            task_id: task.id,
            task_name: task.name.clone(),
            reason: reason.to_owned(),
        }) {
            tracing::warn!(%error, task_id = %task.id, "发布任务失败事件失败");
        }
    }
}

fn validate_name(name: &str) -> Result<(), AppError> {
    if name.trim().is_empty() {
        return Err(validation("任务名称不能为空"));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(validation(format!(
            "任务名称不能超过 {MAX_NAME_LENGTH} 个字符"
        )));
    }
    Ok(())
}

fn validate_schedule(schedule: &TaskSchedule, now: OffsetDateTime) -> Result<(), AppError> {
    match schedule {
        TaskSchedule::Once { at } => {
            if *at <= now {
                return Err(validation("一次性任务的执行时间必须晚于当前时间"));
            }
        }
        TaskSchedule::Every { seconds } => {
            if *seconds == 0 {
                return Err(validation("调度周期必须大于 0"));
            }
            if *seconds > MAX_INTERVAL_SECONDS {
                return Err(validation("调度周期不能超过 366 天"));
            }
        }
    }
    Ok(())
}

fn ensure_send_text_only(rule: &AutomationRule) -> Result<(), AppError> {
    if rule.actions.is_empty() {
        return Err(validation("关联规则没有可执行的动作"));
    }
    if rule
        .actions
        .iter()
        .any(|action| !matches!(action, Action::SendText { .. }))
    {
        return Err(validation("定时任务只能执行规则的发送文本动作"));
    }
    Ok(())
}

fn next_run_at(schedule: &TaskSchedule, now: OffsetDateTime) -> OffsetDateTime {
    match schedule {
        TaskSchedule::Once { at } => *at,
        TaskSchedule::Every { seconds } => {
            now + TimeDuration::seconds(seconds_i64(*seconds).unwrap_or(1))
        }
    }
}

fn next_run_at_after_enable(schedule: &TaskSchedule, now: OffsetDateTime) -> OffsetDateTime {
    match schedule {
        TaskSchedule::Once { at } => {
            if *at > now {
                *at
            } else {
                now
            }
        }
        TaskSchedule::Every { seconds } => {
            now + TimeDuration::seconds(seconds_i64(*seconds).unwrap_or(1))
        }
    }
}

fn seconds_i64(seconds: u64) -> Result<i64, AppError> {
    i64::try_from(seconds).map_err(|_| validation("调度周期超出范围"))
}

fn delay_until(target: OffsetDateTime, now: OffsetDateTime) -> StdDuration {
    let delta = target - now;
    if delta <= TimeDuration::ZERO {
        return StdDuration::ZERO;
    }
    let seconds = u64::try_from(delta.whole_seconds()).unwrap_or(u64::MAX);
    let nanos = u32::try_from(delta.subsec_nanoseconds()).unwrap_or(0);
    StdDuration::from_secs(seconds).saturating_add(StdDuration::from_nanos(u64::from(nanos)))
}

fn validation(message: impl Into<String>) -> AppError {
    DomainError::Validation(message.into()).into()
}
