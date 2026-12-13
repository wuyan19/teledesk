//! 自动化规则相关命令。

use tauri::State;
use teledesk_app_core::App;
use teledesk_domain::{
    AccountId, Action, AutomationRule, Condition, RuleExecution, RuleId, Trigger,
};

use crate::commands::CommandError;
use crate::commands::error::parse_uuid;

/// 列出账号下的全部自动化规则。
#[tauri::command]
pub async fn list_rules(
    app: State<'_, App>,
    account_id: String,
) -> Result<Vec<AutomationRule>, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app.context().services.rules.list(account_id).await?)
}

/// 创建自动化规则。
#[tauri::command]
pub async fn rule_create(
    app: State<'_, App>,
    account_id: String,
    name: String,
    trigger: Trigger,
    conditions: Vec<Condition>,
    actions: Vec<Action>,
) -> Result<AutomationRule, CommandError> {
    let account_id = AccountId(parse_uuid(&account_id, "accountId")?);
    Ok(app
        .context()
        .services
        .rules
        .create(account_id, name, trigger, conditions, actions)
        .await?)
}

/// 更新自动化规则。
#[tauri::command]
pub async fn rule_update(
    app: State<'_, App>,
    rule_id: String,
    name: String,
    trigger: Trigger,
    conditions: Vec<Condition>,
    actions: Vec<Action>,
) -> Result<AutomationRule, CommandError> {
    let rule_id = RuleId(parse_uuid(&rule_id, "ruleId")?);
    Ok(app
        .context()
        .services
        .rules
        .update(rule_id, name, trigger, conditions, actions)
        .await?)
}

/// 启用或停用自动化规则。
#[tauri::command]
pub async fn rule_set_enabled(
    app: State<'_, App>,
    rule_id: String,
    enabled: bool,
) -> Result<AutomationRule, CommandError> {
    let rule_id = RuleId(parse_uuid(&rule_id, "ruleId")?);
    Ok(app
        .context()
        .services
        .rules
        .set_enabled(rule_id, enabled)
        .await?)
}

/// 删除自动化规则。
#[tauri::command]
pub async fn rule_delete(app: State<'_, App>, rule_id: String) -> Result<bool, CommandError> {
    let rule_id = RuleId(parse_uuid(&rule_id, "ruleId")?);
    Ok(app.context().services.rules.delete(rule_id).await?)
}

/// 读取规则执行记录；不传 `rule_id` 时返回全部规则的最近记录。
#[tauri::command]
pub async fn rule_executions(
    app: State<'_, App>,
    rule_id: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<RuleExecution>, CommandError> {
    let rule_id = rule_id
        .as_deref()
        .map(|value| parse_uuid(value, "ruleId").map(RuleId))
        .transpose()?;
    // 上限防止一次调用把整张执行记录表读进内存。
    let limit = limit.unwrap_or(50).clamp(1, 500);
    Ok(app
        .context()
        .services
        .rules
        .executions(rule_id, limit)
        .await?)
}
