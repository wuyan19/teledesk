//! 自动化规则仓储实现。规则定义以 JSON 保存，便于规则模型演进。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use teledesk_domain::{
    AccountId, Action, AutomationRule, ChatId, Condition, DomainError, MessageId, RuleExecution,
    RuleId, RuleRepository, Trigger,
};

use crate::convert::{
    execution_status_from_str, execution_status_to_str, from_bool, from_json, from_millis,
    storage_error, to_bool, to_json, to_millis, uuid_from_str,
};

const SELECT_ALL: &str = "SELECT id, account_id, name, enabled, definition, created_at, \
     updated_at FROM automation_rules WHERE account_id = ? ORDER BY created_at ASC";
const SELECT_ONE: &str = "SELECT id, account_id, name, enabled, definition, created_at, \
     updated_at FROM automation_rules WHERE id = ?";
const UPSERT: &str = "INSERT INTO automation_rules (id, account_id, name, enabled, definition, \
     created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET \
     account_id = excluded.account_id, name = excluded.name, enabled = excluded.enabled, \
     definition = excluded.definition, updated_at = excluded.updated_at";
const SELECT_EXECUTIONS: &str = "SELECT id, rule_id, rule_name, account_id, chat_id, message_id, \
     status, detail, error, triggered_at FROM rule_executions \
     ORDER BY triggered_at DESC LIMIT ?";
const SELECT_EXECUTIONS_BY_RULE: &str = "SELECT id, rule_id, rule_name, account_id, chat_id, \
     message_id, status, detail, error, triggered_at FROM rule_executions WHERE rule_id = ? \
     ORDER BY triggered_at DESC LIMIT ?";
const INSERT_EXECUTION: &str = "INSERT INTO rule_executions (id, rule_id, rule_name, account_id, \
     chat_id, message_id, status, detail, error, triggered_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

/// 规则定义的持久化结构。
#[derive(Debug, Serialize, Deserialize)]
struct RuleDefinition {
    trigger: Trigger,
    conditions: Vec<Condition>,
    actions: Vec<Action>,
}

/// SQLite 规则仓储。
#[derive(Debug, Clone)]
pub struct SqliteRuleRepository {
    pool: SqlitePool,
}

impl SqliteRuleRepository {
    /// 创建仓储。
    #[must_use]
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct RuleRow {
    id: String,
    /// 阶段 5 之前的规则没有账号归属，读取时视为不存在。
    account_id: Option<String>,
    name: String,
    enabled: i64,
    definition: String,
    created_at: i64,
    updated_at: i64,
}

impl TryFrom<RuleRow> for AutomationRule {
    type Error = DomainError;

    fn try_from(row: RuleRow) -> Result<Self, Self::Error> {
        let definition = from_json::<RuleDefinition>(&row.definition)?;
        let account_id = row
            .account_id
            .as_deref()
            .ok_or_else(|| DomainError::Storage("规则缺少归属账号".to_owned()))?;
        Ok(Self {
            id: RuleId(uuid_from_str(&row.id)?),
            account_id: AccountId(uuid_from_str(account_id)?),
            name: row.name,
            enabled: from_bool(row.enabled),
            trigger: definition.trigger,
            conditions: definition.conditions,
            actions: definition.actions,
            created_at: from_millis(row.created_at)?,
            updated_at: from_millis(row.updated_at)?,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ExecutionRow {
    id: String,
    rule_id: String,
    rule_name: String,
    account_id: String,
    chat_id: i64,
    message_id: i64,
    status: String,
    detail: String,
    error: Option<String>,
    triggered_at: i64,
}

impl TryFrom<ExecutionRow> for RuleExecution {
    type Error = DomainError;

    fn try_from(row: ExecutionRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: uuid_from_str(&row.id)?,
            rule_id: RuleId(uuid_from_str(&row.rule_id)?),
            rule_name: row.rule_name,
            account_id: AccountId(uuid_from_str(&row.account_id)?),
            chat_id: ChatId(row.chat_id),
            message_id: MessageId(row.message_id),
            status: execution_status_from_str(&row.status)?,
            detail: row.detail,
            error: row.error,
            triggered_at: from_millis(row.triggered_at)?,
        })
    }
}

#[async_trait]
impl RuleRepository for SqliteRuleRepository {
    async fn list(&self, account_id: AccountId) -> Result<Vec<AutomationRule>, DomainError> {
        let rows = sqlx::query_as::<_, RuleRow>(SELECT_ALL)
            .bind(account_id.0.to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(storage_error)?;
        rows.into_iter().map(AutomationRule::try_from).collect()
    }

    async fn find(&self, id: RuleId) -> Result<Option<AutomationRule>, DomainError> {
        let row = sqlx::query_as::<_, RuleRow>(SELECT_ONE)
            .bind(id.0.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(storage_error)?;
        match row {
            Some(row) if row.account_id.is_none() => Ok(None),
            other => other.map(AutomationRule::try_from).transpose(),
        }
    }

    async fn save(&self, rule: &AutomationRule) -> Result<(), DomainError> {
        let definition = RuleDefinition {
            trigger: rule.trigger.clone(),
            conditions: rule.conditions.clone(),
            actions: rule.actions.clone(),
        };
        sqlx::query(UPSERT)
            .bind(rule.id.0.to_string())
            .bind(rule.account_id.0.to_string())
            .bind(&rule.name)
            .bind(to_bool(rule.enabled))
            .bind(to_json(&definition)?)
            .bind(to_millis(rule.created_at))
            .bind(to_millis(rule.updated_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn delete(&self, id: RuleId) -> Result<bool, DomainError> {
        let result = sqlx::query("DELETE FROM automation_rules WHERE id = ?")
            .bind(id.0.to_string())
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(result.rows_affected() > 0)
    }

    async fn append_execution(&self, execution: &RuleExecution) -> Result<(), DomainError> {
        sqlx::query(INSERT_EXECUTION)
            .bind(execution.id.to_string())
            .bind(execution.rule_id.0.to_string())
            .bind(&execution.rule_name)
            .bind(execution.account_id.0.to_string())
            .bind(execution.chat_id.0)
            .bind(execution.message_id.0)
            .bind(execution_status_to_str(execution.status))
            .bind(&execution.detail)
            .bind(&execution.error)
            .bind(to_millis(execution.triggered_at))
            .execute(&self.pool)
            .await
            .map_err(storage_error)?;
        Ok(())
    }

    async fn list_executions(
        &self,
        rule_id: Option<RuleId>,
        limit: u32,
    ) -> Result<Vec<RuleExecution>, DomainError> {
        let limit = i64::from(limit);
        let rows = match rule_id {
            Some(rule_id) => {
                sqlx::query_as::<_, ExecutionRow>(SELECT_EXECUTIONS_BY_RULE)
                    .bind(rule_id.0.to_string())
                    .bind(limit)
                    .fetch_all(&self.pool)
                    .await
            }
            None => {
                sqlx::query_as::<_, ExecutionRow>(SELECT_EXECUTIONS)
                    .bind(limit)
                    .fetch_all(&self.pool)
                    .await
            }
        }
        .map_err(storage_error)?;
        rows.into_iter().map(RuleExecution::try_from).collect()
    }
}
