//! 自动化规则用例。

use std::sync::Arc;

use teledesk_automation::{EvaluationContext, evaluate};
use teledesk_domain::{
    AutomationRule, DomainEvent, Message, RuleExecution, RuleId, RuleRepository,
};
use teledesk_event_bus::EventBus;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::AppError;

/// 自动化规则服务。
pub struct RuleService {
    rules: Arc<dyn RuleRepository>,
    events: Arc<EventBus>,
}

impl RuleService {
    /// 创建服务。
    #[must_use]
    pub fn new(rules: Arc<dyn RuleRepository>, events: Arc<EventBus>) -> Self {
        Self { rules, events }
    }

    /// 列出全部规则。
    pub async fn list(&self) -> Result<Vec<AutomationRule>, AppError> {
        Ok(self.rules.list().await?)
    }

    /// 读取规则。
    pub async fn get(&self, rule_id: RuleId) -> Result<AutomationRule, AppError> {
        self.rules
            .find(rule_id)
            .await?
            .ok_or(AppError::RuleNotFound(rule_id))
    }

    /// 新增或更新规则。
    pub async fn save(&self, rule: &AutomationRule) -> Result<(), AppError> {
        Ok(self.rules.save(rule).await?)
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

    /// 删除规则。
    pub async fn delete(&self, rule_id: RuleId) -> Result<bool, AppError> {
        Ok(self.rules.delete(rule_id).await?)
    }

    /// 对一条消息求值全部规则；命中的规则会写入执行记录并广播事件。
    pub async fn evaluate_message(
        &self,
        message: &Message,
    ) -> Result<Vec<RuleExecution>, AppError> {
        let rules = self.rules.list().await?;
        let context = EvaluationContext::from_message(message);
        let mut executions = Vec::new();

        for rule in rules {
            let evaluation = evaluate(&rule, &context);
            if !evaluation.matched {
                continue;
            }

            executions.push(RuleExecution {
                id: Uuid::new_v4(),
                rule_id: rule.id,
                rule_name: rule.name.clone(),
                matched: true,
                triggered_at: OffsetDateTime::now_utc(),
            });
            self.events
                .publish_domain_event(DomainEvent::AutomationTriggered {
                    rule_id: rule.id,
                    rule_name: rule.name,
                })?;
        }

        Ok(executions)
    }
}
