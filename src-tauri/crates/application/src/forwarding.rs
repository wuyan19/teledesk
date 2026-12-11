//! 转发用例：映射维护、计划计算、执行、重试与日志。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use teledesk_domain::{
    AccountId, ChatId, DomainError, DomainEvent, ForwardFilters, ForwardLog, ForwardMapping,
    ForwardReplacement, ForwardRepository, ForwardStatus, ForwardStrategy, MappingId,
    MappingStatus, Message, MessageKind,
};
use teledesk_event_bus::EventBus;
use teledesk_forwarding::{ForwardPlan, ForwardPlanner};
use teledesk_telegram_adapter::{TdlibClient, TelegramClientRegistry};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::AppError;

/// 单个目标最多尝试次数。
const MAX_ATTEMPTS: u32 = 3;
/// 第 `attempt` 次失败后的等待时间；随尝试次数线性增长。
const RETRY_DELAY: Duration = Duration::from_millis(800);

/// 消息转发服务。
pub struct ForwardService {
    mappings: Arc<dyn ForwardRepository>,
    planner: Arc<ForwardPlanner>,
    clients: Arc<TelegramClientRegistry>,
    events: Arc<EventBus>,
}

impl ForwardService {
    /// 创建服务。
    #[must_use]
    pub fn new(
        mappings: Arc<dyn ForwardRepository>,
        planner: Arc<ForwardPlanner>,
        clients: Arc<TelegramClientRegistry>,
        events: Arc<EventBus>,
    ) -> Self {
        Self {
            mappings,
            planner,
            clients,
            events,
        }
    }

    /// 列出账号的转发映射。
    pub async fn list_mappings(
        &self,
        account_id: AccountId,
    ) -> Result<Vec<ForwardMapping>, AppError> {
        Ok(self.mappings.list_mappings(account_id).await?)
    }

    /// 创建转发映射。
    pub async fn create_mapping(
        &self,
        account_id: AccountId,
        source_chat_id: ChatId,
        target_chat_ids: Vec<ChatId>,
        strategy: ForwardStrategy,
        filters: ForwardFilters,
    ) -> Result<ForwardMapping, AppError> {
        let now = OffsetDateTime::now_utc();
        let mapping = ForwardMapping {
            id: MappingId::new(),
            account_id,
            source_chat_id,
            target_chat_ids,
            status: MappingStatus::Enabled,
            strategy,
            filters,
            created_at: now,
            updated_at: now,
        };
        validate_mapping(&mapping)?;
        self.ensure_acyclic(&mapping).await?;
        self.mappings.save_mapping(&mapping).await?;
        Ok(mapping)
    }

    /// 更新映射的来源、目标、策略与过滤条件；创建时间与账号保持不变。
    pub async fn update_mapping(
        &self,
        mapping_id: MappingId,
        source_chat_id: ChatId,
        target_chat_ids: Vec<ChatId>,
        strategy: ForwardStrategy,
        filters: ForwardFilters,
    ) -> Result<ForwardMapping, AppError> {
        let mut mapping = self
            .mappings
            .find_mapping(mapping_id)
            .await?
            .ok_or(AppError::MappingNotFound(mapping_id))?;
        mapping.source_chat_id = source_chat_id;
        mapping.target_chat_ids = target_chat_ids;
        mapping.strategy = strategy;
        mapping.filters = filters;
        mapping.updated_at = OffsetDateTime::now_utc();
        validate_mapping(&mapping)?;
        self.ensure_acyclic(&mapping).await?;
        self.mappings.save_mapping(&mapping).await?;
        Ok(mapping)
    }

    /// 拒绝会在映射图中形成环路的配置，避免消息在会话之间无限转发。
    ///
    /// 现有映射在创建时已保证无环，因此只需检查「新目标能否走回源会话」。
    async fn ensure_acyclic(&self, candidate: &ForwardMapping) -> Result<(), AppError> {
        let existing = self.mappings.list_mappings(candidate.account_id).await?;
        let mut graph: HashMap<ChatId, Vec<ChatId>> = HashMap::new();
        for mapping in existing.iter().filter(|mapping| mapping.id != candidate.id) {
            graph
                .entry(mapping.source_chat_id)
                .or_default()
                .extend(mapping.target_chat_ids.iter().copied());
        }
        graph
            .entry(candidate.source_chat_id)
            .or_default()
            .extend(candidate.target_chat_ids.iter().copied());

        let mut visited = Vec::new();
        let mut stack = candidate.target_chat_ids.clone();
        while let Some(chat_id) = stack.pop() {
            if chat_id == candidate.source_chat_id {
                return Err(DomainError::Validation(
                    "转发映射形成环路，会造成消息无限转发".to_owned(),
                )
                .into());
            }
            if visited.contains(&chat_id) {
                continue;
            }
            visited.push(chat_id);
            if let Some(targets) = graph.get(&chat_id) {
                stack.extend(targets.iter().copied());
            }
        }
        Ok(())
    }

    /// 启用或暂停映射。
    pub async fn set_status(
        &self,
        mapping_id: MappingId,
        status: MappingStatus,
    ) -> Result<ForwardMapping, AppError> {
        let mut mapping = self
            .mappings
            .find_mapping(mapping_id)
            .await?
            .ok_or(AppError::MappingNotFound(mapping_id))?;
        mapping.status = status;
        mapping.updated_at = OffsetDateTime::now_utc();
        self.mappings.save_mapping(&mapping).await?;
        Ok(mapping)
    }

    /// 删除映射。
    pub async fn delete_mapping(&self, mapping_id: MappingId) -> Result<bool, AppError> {
        Ok(self.mappings.delete_mapping(mapping_id).await?)
    }

    /// 读取映射的最近转发记录。
    pub async fn list_logs(
        &self,
        mapping_id: MappingId,
        limit: u32,
    ) -> Result<Vec<ForwardLog>, AppError> {
        Ok(self.mappings.list_logs(mapping_id, limit).await?)
    }

    /// 计算一条消息的转发计划。
    pub async fn plan(&self, message: &Message) -> Result<Vec<ForwardPlan>, AppError> {
        let mappings = self.mappings.list_mappings(message.account_id).await?;
        Ok(self.planner.plan(message, &mappings))
    }

    /// 处理一条新消息：计算计划并逐个目标执行。
    pub async fn dispatch(&self, message: &Message) -> Result<(), AppError> {
        self.dispatch_batch(std::slice::from_ref(message)).await
    }

    /// 处理一组消息（相册）并一次性转发，避免 Telegram 拆分成多条消息。
    pub async fn dispatch_album(&self, messages: &[Message]) -> Result<(), AppError> {
        self.dispatch_batch(messages).await
    }

    /// 批量调度：单个目标的失败只记录日志与事件，不中断其他目标。
    async fn dispatch_batch(&self, messages: &[Message]) -> Result<(), AppError> {
        let Some(first) = messages.first() else {
            return Ok(());
        };
        let mappings = self.mappings.list_mappings(first.account_id).await?;
        let plans = self.planner.plan_batch(messages, &mappings);

        for plan in plans {
            if let Err(error) = self
                .events
                .publish_domain_event(DomainEvent::ForwardStarted {
                    mapping_id: plan.mapping_id,
                    source_chat_id: plan.source_chat_id,
                })
            {
                tracing::warn!(%error, "发布转发开始事件失败");
            }

            for target_chat_id in plan.target_chat_ids.clone() {
                let lookup = if plan.media_album_id != 0 {
                    self.mappings
                        .has_delivered_album(
                            plan.mapping_id,
                            plan.source_chat_id,
                            plan.media_album_id,
                            target_chat_id,
                        )
                        .await
                } else {
                    self.mappings
                        .has_delivered(plan.mapping_id, plan.message_id, target_chat_id)
                        .await
                };
                let delivered = match lookup {
                    Ok(delivered) => delivered,
                    Err(error) => {
                        // 查询失败时不能证明已投递，继续尝试但保留告警；
                        // 日志层随后会记录本次尝试，便于排查重复。
                        tracing::warn!(%error, "转发去重查询失败");
                        false
                    }
                };
                if delivered {
                    self.record(&plan, target_chat_id, ForwardStatus::Duplicate, 0, None)
                        .await;
                    continue;
                }
                self.deliver(messages, &plan, target_chat_id).await;
            }
        }
        Ok(())
    }

    /// 向单个目标投递，失败按策略重试。
    async fn deliver(&self, messages: &[Message], plan: &ForwardPlan, target_chat_id: ChatId) {
        let Some(client) = self.clients.get(plan.account_id) else {
            self.record(
                plan,
                target_chat_id,
                ForwardStatus::Failed,
                1,
                Some("账号未连接"),
            )
            .await;
            self.publish_failed(plan, target_chat_id, "账号未连接");
            return;
        };

        let mut last_error = String::new();
        for attempt in 1..=MAX_ATTEMPTS {
            match send_once(&client, messages, plan, target_chat_id).await {
                Ok(()) => {
                    self.record(
                        plan,
                        target_chat_id,
                        ForwardStatus::Succeeded,
                        attempt,
                        None,
                    )
                    .await;
                    if let Err(error) =
                        self.events
                            .publish_domain_event(DomainEvent::ForwardCompleted {
                                mapping_id: plan.mapping_id,
                                message_id: plan.message_id,
                                target_chat_id,
                            })
                    {
                        tracing::warn!(%error, "发布转发完成事件失败");
                    }
                    return;
                }
                Err(error) => {
                    last_error = error.to_string();
                    tracing::warn!(
                        mapping_id = %plan.mapping_id,
                        message_id = plan.message_id.0,
                        media_album_id = plan.media_album_id,
                        target_chat_id = target_chat_id.0,
                        attempt,
                        %error,
                        "转发尝试失败"
                    );
                    self.record(
                        plan,
                        target_chat_id,
                        ForwardStatus::Failed,
                        attempt,
                        Some(&last_error),
                    )
                    .await;
                    if attempt < MAX_ATTEMPTS {
                        tokio::time::sleep(RETRY_DELAY * attempt).await;
                    }
                }
            }
        }

        self.publish_failed(plan, target_chat_id, &last_error);
    }

    fn publish_failed(&self, plan: &ForwardPlan, target_chat_id: ChatId, reason: &str) {
        if let Err(error) = self
            .events
            .publish_domain_event(DomainEvent::ForwardFailed {
                mapping_id: plan.mapping_id,
                message_id: plan.message_id,
                target_chat_id,
                reason: reason.to_owned(),
            })
        {
            tracing::warn!(%error, "发布转发失败事件失败");
        }
    }

    /// 写入一条转发记录；日志写入失败只告警，不影响执行结果。
    async fn record(
        &self,
        plan: &ForwardPlan,
        target_chat_id: ChatId,
        status: ForwardStatus,
        attempt: u32,
        error: Option<&str>,
    ) {
        let log = ForwardLog {
            id: Uuid::new_v4(),
            mapping_id: plan.mapping_id,
            account_id: plan.account_id,
            source_chat_id: plan.source_chat_id,
            message_id: plan.message_id,
            media_album_id: plan.media_album_id,
            target_chat_id,
            status,
            attempt,
            error: error.map(str::to_owned),
            attempted_at: OffsetDateTime::now_utc(),
        };
        if let Err(error) = self.mappings.append_log(&log).await {
            tracing::warn!(%error, "写入转发记录失败");
        }
    }
}

/// 执行一次投递（不重试）。
async fn send_once(
    client: &TdlibClient,
    messages: &[Message],
    plan: &ForwardPlan,
    target_chat_id: ChatId,
) -> Result<(), AppError> {
    match plan.strategy {
        ForwardStrategy::Native => {
            client
                .forward_messages(
                    target_chat_id,
                    plan.source_chat_id,
                    &plan.message_ids,
                    false,
                )
                .await?;
        }
        ForwardStrategy::Copy => {
            // 文本替换只能作用于单条纯文本消息；相册必须整组复制转发，
            // 否则会丢失媒体或把说明文字单独发成一条。
            if let [message] = messages
                && !plan.replacements.is_empty()
                && message.kind == MessageKind::Text
            {
                let original = message.text.as_deref().unwrap_or_default();
                let replaced = apply_replacements(original, &plan.replacements);
                if !replaced.trim().is_empty() {
                    client.send_text_message(target_chat_id, &replaced).await?;
                    return Ok(());
                }
            }
            client
                .forward_messages(target_chat_id, plan.source_chat_id, &plan.message_ids, true)
                .await?;
        }
    }
    Ok(())
}

/// 按顺序应用文本替换。
fn apply_replacements(text: &str, replacements: &[ForwardReplacement]) -> String {
    let mut result = text.to_owned();
    for replacement in replacements {
        if replacement.from.is_empty() {
            continue;
        }
        result = result.replace(&replacement.from, &replacement.to);
    }
    result
}

/// 校验映射配置。
fn validate_mapping(mapping: &ForwardMapping) -> Result<(), AppError> {
    if mapping.target_chat_ids.is_empty() {
        return Err(DomainError::Validation("转发映射至少需要一个目标会话".to_owned()).into());
    }
    if mapping.target_chat_ids.contains(&mapping.source_chat_id) {
        return Err(DomainError::Validation("目标会话不能与源会话相同".to_owned()).into());
    }

    let mut unique = mapping.target_chat_ids.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != mapping.target_chat_ids.len() {
        return Err(DomainError::Validation("目标会话存在重复项".to_owned()).into());
    }

    if mapping
        .filters
        .keywords
        .iter()
        .any(|keyword| keyword.trim().is_empty())
    {
        return Err(DomainError::Validation("关键词不能为空".to_owned()).into());
    }
    if mapping
        .filters
        .replacements
        .iter()
        .any(|replacement| replacement.from.trim().is_empty())
    {
        return Err(DomainError::Validation("文本替换的被替换内容不能为空".to_owned()).into());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_replacements_in_order() {
        let replacements = vec![
            ForwardReplacement {
                from: "广告".to_owned(),
                to: "推广".to_owned(),
            },
            ForwardReplacement {
                from: "推广".to_owned(),
                to: "活动".to_owned(),
            },
        ];

        assert_eq!(
            apply_replacements("这是一条广告", &replacements),
            "这是一条活动"
        );
    }

    #[test]
    fn validates_mapping_constraints() {
        let now = OffsetDateTime::now_utc();
        let mut mapping = ForwardMapping {
            id: MappingId::new(),
            account_id: AccountId::new(),
            source_chat_id: ChatId(-100),
            target_chat_ids: vec![ChatId(-200), ChatId(-200)],
            status: MappingStatus::Enabled,
            strategy: ForwardStrategy::Native,
            filters: ForwardFilters::default(),
            created_at: now,
            updated_at: now,
        };

        assert!(validate_mapping(&mapping).is_err(), "重复目标应被拒绝");
        mapping.target_chat_ids = vec![ChatId(-100)];
        assert!(validate_mapping(&mapping).is_err(), "目标等于源应被拒绝");
        mapping.target_chat_ids = vec![ChatId(-200)];
        mapping.filters.keywords = vec!["  ".to_owned()];
        assert!(validate_mapping(&mapping).is_err(), "空关键词应被拒绝");
        mapping.filters.keywords = vec!["促销".to_owned()];
        mapping.filters.replacements = vec![ForwardReplacement {
            from: String::new(),
            to: "x".to_owned(),
        }];
        assert!(validate_mapping(&mapping).is_err(), "空替换源应被拒绝");
        mapping.filters.replacements.clear();
        assert!(validate_mapping(&mapping).is_ok());
    }
}
