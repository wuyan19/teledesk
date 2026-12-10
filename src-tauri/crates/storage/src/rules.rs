//! 自动化规则仓储实现。规则定义以 JSON 保存，便于规则模型演进。

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use teledesk_domain::{
    Action, AutomationRule, Condition, DomainError, RuleId, RuleRepository, Trigger,
};

use crate::convert::{
    from_bool, from_json, from_millis, storage_error, to_bool, to_json, to_millis, uuid_from_str,
};

const SELECT_ALL: &str = "SELECT id, name, enabled, definition, created_at, updated_at \
     FROM automation_rules ORDER BY created_at ASC";
const SELECT_ONE: &str = "SELECT id, name, enabled, definition, created_at, updated_at \
     FROM automation_rules WHERE id = ?";
const UPSERT: &str = "INSERT INTO automation_rules (id, name, enabled, definition, created_at, \
     updated_at) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET \
     name = excluded.name, enabled = excluded.enabled, definition = excluded.definition, \
     updated_at = excluded.updated_at";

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
        Ok(Self {
            id: RuleId(uuid_from_str(&row.id)?),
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

#[async_trait]
impl RuleRepository for SqliteRuleRepository {
    async fn list(&self) -> Result<Vec<AutomationRule>, DomainError> {
        let rows = sqlx::query_as::<_, RuleRow>(SELECT_ALL)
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
        row.map(AutomationRule::try_from).transpose()
    }

    async fn save(&self, rule: &AutomationRule) -> Result<(), DomainError> {
        let definition = RuleDefinition {
            trigger: rule.trigger.clone(),
            conditions: rule.conditions.clone(),
            actions: rule.actions.clone(),
        };
        sqlx::query(UPSERT)
            .bind(rule.id.0.to_string())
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
}
