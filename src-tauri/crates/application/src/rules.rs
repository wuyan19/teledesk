//! 自动化规则用例：规则维护、消息求值、动作执行与执行记录。
//!
//! 规则归属账号，只在所属账号收到的消息上求值；动作里的会话 ID 也按该账号解释。
//! 自己发出的消息不触发规则（见 ADR-007）：否则「发送文本」动作会把新消息再次
//! 送进事件流，形成自激循环。

use std::sync::Arc;

use teledesk_automation::{EvaluationContext, evaluate};
use teledesk_domain::{
    AccountId, AccountRepository, Action, AutomationRule, ChatId, Condition, DomainError,
    DomainEvent, ExecutionStatus, Message, RuleExecution, RuleId, RuleRepository, Trigger,
};
use teledesk_event_bus::EventBus;
use teledesk_telegram_adapter::TelegramClientRegistry;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{AppError, MessageService};

/// 单条规则允许的动作数上限，避免一次命中触发过多请求。
const MAX_ACTIONS: usize = 20;
/// 单条规则允许的转发目标数上限。
const MAX_FORWARD_TARGETS: usize = 20;
/// 条件嵌套深度上限，防止恶意或误操作构造过深的规则。
const MAX_CONDITION_DEPTH: usize = 8;
/// 规则名称最大长度（字符）。
const MAX_NAME_LENGTH: usize = 120;
/// 固定文本消息的最大长度（字符），与 Telegram 上限一致。
const MAX_TEXT_LENGTH: usize = 4096;

/// 自动化规则服务。
pub struct RuleService {
    rules: Arc<dyn RuleRepository>,
    accounts: Arc<dyn AccountRepository>,
    messages: Arc<MessageService>,
    clients: Arc<TelegramClientRegistry>,
    events: Arc<EventBus>,
}

impl RuleService {
    /// 创建服务。
    #[must_use]
    pub fn new(
        rules: Arc<dyn RuleRepository>,
        accounts: Arc<dyn AccountRepository>,
        messages: Arc<MessageService>,
        clients: Arc<TelegramClientRegistry>,
        events: Arc<EventBus>,
    ) -> Self {
        Self {
            rules,
            accounts,
            messages,
            clients,
            events,
        }
    }

    /// 列出账号下的全部规则。
    pub async fn list(&self, account_id: AccountId) -> Result<Vec<AutomationRule>, AppError> {
        Ok(self.rules.list(account_id).await?)
    }

    /// 读取规则。
    pub async fn get(&self, rule_id: RuleId) -> Result<AutomationRule, AppError> {
        self.rules
            .find(rule_id)
            .await?
            .ok_or(AppError::RuleNotFound(rule_id))
    }

    /// 创建规则。
    pub async fn create(
        &self,
        account_id: AccountId,
        name: String,
        trigger: Trigger,
        conditions: Vec<Condition>,
        actions: Vec<Action>,
    ) -> Result<AutomationRule, AppError> {
        self.accounts
            .find(account_id)
            .await?
            .ok_or(AppError::AccountNotFound(account_id))?;

        let now = OffsetDateTime::now_utc();
        let rule = AutomationRule {
            id: RuleId::new(),
            account_id,
            name: name.trim().to_owned(),
            enabled: true,
            trigger,
            conditions,
            actions,
            created_at: now,
            updated_at: now,
        };
        validate_rule(&rule)?;
        self.rules.save(&rule).await?;
        Ok(rule)
    }

    /// 更新规则名称、触发器、条件与动作；账号与创建时间保持不变。
    pub async fn update(
        &self,
        rule_id: RuleId,
        name: String,
        trigger: Trigger,
        conditions: Vec<Condition>,
        actions: Vec<Action>,
    ) -> Result<AutomationRule, AppError> {
        let mut rule = self.get(rule_id).await?;
        rule.name = name.trim().to_owned();
        rule.trigger = trigger;
        rule.conditions = conditions;
        rule.actions = actions;
        rule.updated_at = OffsetDateTime::now_utc();
        validate_rule(&rule)?;
        self.rules.save(&rule).await?;
        Ok(rule)
    }

    /// 启用或停用规则。
    pub async fn set_enabled(
        &self,
        rule_id: RuleId,
        enabled: bool,
    ) -> Result<AutomationRule, AppError> {
        let mut rule = self.get(rule_id).await?;
        rule.enabled = enabled;
        rule.updated_at = OffsetDateTime::now_utc();
        self.rules.save(&rule).await?;
        Ok(rule)
    }

    /// 删除规则；执行记录保留，便于事后追溯。
    pub async fn delete(&self, rule_id: RuleId) -> Result<bool, AppError> {
        Ok(self.rules.delete(rule_id).await?)
    }

    /// 读取执行记录；`rule_id` 为空时返回全部规则最近记录。
    pub async fn executions(
        &self,
        rule_id: Option<RuleId>,
        limit: u32,
    ) -> Result<Vec<RuleExecution>, AppError> {
        Ok(self.rules.list_executions(rule_id, limit).await?)
    }

    /// 对一条消息求值账号下的全部规则，并执行命中规则的动作。
    ///
    /// 返回本次产生的执行记录；单条规则的动作失败不影响其他规则。
    pub async fn execute_message(&self, message: &Message) -> Result<Vec<RuleExecution>, AppError> {
        let account = self
            .accounts
            .find(message.account_id)
            .await?
            .ok_or(AppError::AccountNotFound(message.account_id))?;

        if is_own_message(account.telegram_user_id, message) {
            tracing::debug!(
                account_id = %message.account_id,
                chat_id = message.chat_id.0,
                message_id = message.id.0,
                "忽略自己发出的消息，不参与规则求值"
            );
            return Ok(Vec::new());
        }

        let rules = self.rules.list(message.account_id).await?;
        let context = EvaluationContext::from_message(message);
        let mut executions = Vec::new();

        for rule in rules {
            let evaluation = evaluate(&rule, &context);
            if !evaluation.matched {
                continue;
            }

            self.publish(DomainEvent::AutomationTriggered {
                account_id: rule.account_id,
                rule_id: rule.id,
                rule_name: rule.name.clone(),
            });

            let (detail, error) = self.run_actions(&rule, message).await;
            let execution = RuleExecution {
                id: Uuid::new_v4(),
                rule_id: rule.id,
                rule_name: rule.name.clone(),
                account_id: rule.account_id,
                chat_id: message.chat_id,
                message_id: message.id,
                status: if error.is_some() {
                    ExecutionStatus::Failed
                } else {
                    ExecutionStatus::Succeeded
                },
                detail,
                error: error.clone(),
                triggered_at: OffsetDateTime::now_utc(),
            };

            if let Err(append_error) = self.rules.append_execution(&execution).await {
                tracing::warn!(
                    rule_id = %rule.id,
                    error = %append_error,
                    "写入规则执行记录失败"
                );
            }

            if let Some(reason) = error {
                self.publish(DomainEvent::AutomationFailed {
                    account_id: rule.account_id,
                    rule_id: rule.id,
                    rule_name: rule.name.clone(),
                    reason,
                });
            }

            executions.push(execution);
        }

        Ok(executions)
    }

    /// 依次执行规则动作，返回动作摘要与合并后的错误。
    async fn run_actions(
        &self,
        rule: &AutomationRule,
        message: &Message,
    ) -> (String, Option<String>) {
        let mut details = Vec::new();
        let mut errors = Vec::new();

        for action in &rule.actions {
            match action {
                Action::ForwardTo { chat_ids } => {
                    for target_chat_id in chat_ids {
                        if *target_chat_id == message.chat_id {
                            details.push(format!("跳过自身会话 #{}", target_chat_id.0));
                            continue;
                        }
                        match self.forward(message, *target_chat_id).await {
                            Ok(()) => details.push(format!("转发 → #{}", target_chat_id.0)),
                            Err(error) => {
                                errors.push(format!("转发到 #{} 失败：{error}", target_chat_id.0))
                            }
                        }
                    }
                }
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
            }
        }

        let error = (!errors.is_empty()).then(|| errors.join("；"));
        (details.join("；"), error)
    }

    /// 原生转发一条消息到目标会话。
    async fn forward(&self, message: &Message, target_chat_id: ChatId) -> Result<(), AppError> {
        let client = self
            .clients
            .get(message.account_id)
            .ok_or(AppError::AccountNotConnected(message.account_id))?;
        let forwarded = client
            .forward_messages(target_chat_id, message.chat_id, &[message.id], false)
            .await?;
        match forwarded.first() {
            Some(Some(_)) => Ok(()),
            _ => Err(DomainError::Validation("Telegram 拒绝了这次转发".to_owned()).into()),
        }
    }

    fn publish(&self, event: DomainEvent) {
        if let Err(error) = self.events.publish_domain_event(event) {
            tracing::warn!(%error, "发布规则事件失败");
        }
    }
}

/// 消息是否由账号本人发出（应用内发送或同一账号的其他设备）。
///
/// 频道消息的发送者为频道本身，`sender_id` 为空或不是账号用户，不会命中。
fn is_own_message(telegram_user_id: Option<i64>, message: &Message) -> bool {
    match (telegram_user_id, message.sender_id) {
        (Some(own_id), Some(sender_id)) => own_id == sender_id.0,
        _ => false,
    }
}

fn validate_rule(rule: &AutomationRule) -> Result<(), AppError> {
    if rule.name.trim().is_empty() {
        return Err(DomainError::Validation("规则名称不能为空".to_owned()).into());
    }
    if rule.name.chars().count() > MAX_NAME_LENGTH {
        return Err(
            DomainError::Validation(format!("规则名称不能超过 {MAX_NAME_LENGTH} 个字符")).into(),
        );
    }
    if rule.actions.is_empty() {
        return Err(DomainError::Validation("规则至少需要一个动作".to_owned()).into());
    }
    if rule.actions.len() > MAX_ACTIONS {
        return Err(DomainError::Validation(format!("单条规则最多 {MAX_ACTIONS} 个动作")).into());
    }
    if let Trigger::Timer { interval_seconds } = &rule.trigger {
        if *interval_seconds == 0 {
            return Err(DomainError::Validation("定时触发间隔必须大于 0".to_owned()).into());
        }
        if !rule.conditions.is_empty() {
            return Err(DomainError::Validation(
                "定时触发器没有消息上下文，不能配置消息条件".to_owned(),
            )
            .into());
        }
        if rule
            .actions
            .iter()
            .any(|action| !matches!(action, Action::SendText { .. }))
        {
            return Err(DomainError::Validation(
                "定时触发器没有来源消息，只能执行发送文本动作".to_owned(),
            )
            .into());
        }
    }

    for condition in &rule.conditions {
        validate_condition(condition, 0)?;
    }
    for action in &rule.actions {
        validate_action(action)?;
    }
    Ok(())
}

fn validate_condition(condition: &Condition, depth: usize) -> Result<(), AppError> {
    if depth > MAX_CONDITION_DEPTH {
        return Err(DomainError::Validation("条件嵌套层级过深".to_owned()).into());
    }

    match condition {
        Condition::KeywordAny { keywords } | Condition::KeywordAll { keywords } => {
            if keywords.is_empty() {
                return Err(
                    DomainError::Validation("关键词条件至少需要一个关键词".to_owned()).into(),
                );
            }
            if keywords.iter().any(|keyword| keyword.trim().is_empty()) {
                return Err(DomainError::Validation("关键词不能为空".to_owned()).into());
            }
        }
        Condition::MessageKindIn { kinds } => {
            if kinds.is_empty() {
                return Err(
                    DomainError::Validation("消息类型条件至少需要一种类型".to_owned()).into(),
                );
            }
        }
        Condition::ChatIn { chat_ids } => {
            if chat_ids.is_empty() {
                return Err(DomainError::Validation("会话条件至少需要一个会话".to_owned()).into());
            }
        }
        Condition::SenderIn { user_ids } => {
            if user_ids.is_empty() {
                return Err(
                    DomainError::Validation("发送者条件至少需要一个用户".to_owned()).into(),
                );
            }
        }
        Condition::Not { condition } => validate_condition(condition, depth + 1)?,
        Condition::All { conditions } | Condition::Any { conditions } => {
            if conditions.is_empty() {
                return Err(DomainError::Validation("组合条件不能为空".to_owned()).into());
            }
            for condition in conditions {
                validate_condition(condition, depth + 1)?;
            }
        }
    }
    Ok(())
}

fn validate_action(action: &Action) -> Result<(), AppError> {
    match action {
        Action::ForwardTo { chat_ids } => {
            if chat_ids.is_empty() {
                return Err(
                    DomainError::Validation("转发动作至少需要一个目标会话".to_owned()).into(),
                );
            }
            if chat_ids.len() > MAX_FORWARD_TARGETS {
                return Err(DomainError::Validation(format!(
                    "单个转发动作最多 {MAX_FORWARD_TARGETS} 个目标"
                ))
                .into());
            }
            let mut unique = chat_ids.clone();
            unique.sort();
            unique.dedup();
            if unique.len() != chat_ids.len() {
                return Err(DomainError::Validation("转发目标存在重复项".to_owned()).into());
            }
        }
        Action::SendText { chat_id, text } => {
            if chat_id.0 == 0 {
                return Err(
                    DomainError::Validation("发送文本需要有效的目标会话".to_owned()).into(),
                );
            }
            if text.trim().is_empty() {
                return Err(DomainError::Validation("发送的文本不能为空".to_owned()).into());
            }
            if text.chars().count() > MAX_TEXT_LENGTH {
                return Err(DomainError::Validation(format!(
                    "发送文本不能超过 {MAX_TEXT_LENGTH} 个字符"
                ))
                .into());
            }
        }
    }
    Ok(())
}
