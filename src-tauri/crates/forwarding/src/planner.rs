//! 转发计划计算：映射匹配、过滤条件与重复检测。

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

use teledesk_domain::{
    AccountId, ChatId, ForwardFilters, ForwardMapping, ForwardReplacement, ForwardStrategy,
    MappingId, MappingStatus, Message, MessageId,
};

/// 一个待执行的转发计划。
///
/// 阶段 4 由 Application 层把计划转换为 `ForwardRequest`，调用 Telegram Adapter，
/// 并把结果写入转发记录（架构 10）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardPlan {
    /// 命中的映射。
    pub mapping_id: MappingId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 源消息。
    pub message_id: MessageId,
    /// 目标会话。
    pub target_chat_ids: Vec<ChatId>,
    /// 转发策略。
    pub strategy: ForwardStrategy,
    /// 复制策略下的文本替换规则。
    pub replacements: Vec<ForwardReplacement>,
}

/// 进程内去重缓存上限；超出后清空，权威去重仍由 SQLite 日志保证。
const MAX_SEEN: usize = 10_000;

/// 转发计划器。
///
/// 去重以 `(映射, 消息)` 为单位。进程内缓存只用于挡住同一进程内的重复事件；
/// 跨重启的幂等由 `ForwardService` 查询转发日志完成。
#[derive(Debug, Default)]
pub struct ForwardPlanner {
    seen: Mutex<HashSet<(MappingId, MessageId)>>,
}

impl ForwardPlanner {
    /// 创建计划器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 计算一条消息应产生的转发计划。
    #[must_use]
    pub fn plan(&self, message: &Message, mappings: &[ForwardMapping]) -> Vec<ForwardPlan> {
        let mut seen = self.seen();
        if seen.len() >= MAX_SEEN {
            seen.clear();
        }
        mappings
            .iter()
            .filter(|mapping| mapping.status == MappingStatus::Enabled)
            .filter(|mapping| mapping.account_id == message.account_id)
            .filter(|mapping| mapping.source_chat_id == message.chat_id)
            .filter(|mapping| !mapping.target_chat_ids.is_empty())
            .filter(|mapping| accepts(&mapping.filters, message))
            .filter(|mapping| seen.insert((mapping.id, message.id)))
            .map(|mapping| ForwardPlan {
                mapping_id: mapping.id,
                account_id: mapping.account_id,
                source_chat_id: mapping.source_chat_id,
                message_id: message.id,
                target_chat_ids: mapping.target_chat_ids.clone(),
                strategy: mapping.strategy,
                replacements: mapping.filters.replacements.clone(),
            })
            .collect()
    }

    fn seen(&self) -> MutexGuard<'_, HashSet<(MappingId, MessageId)>> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// 判断消息是否满足过滤条件；空集合表示该维度不限制。
fn accepts(filters: &ForwardFilters, message: &Message) -> bool {
    if !filters.message_kinds.is_empty() && !filters.message_kinds.contains(&message.kind) {
        return false;
    }

    match message.sender_id {
        Some(sender_id) => {
            if filters.excluded_sender_ids.contains(&sender_id) {
                return false;
            }
            if !filters.included_sender_ids.is_empty()
                && !filters.included_sender_ids.contains(&sender_id)
            {
                return false;
            }
        }
        None => {
            if !filters.included_sender_ids.is_empty() {
                return false;
            }
        }
    }

    if !filters.keywords.is_empty() {
        let text = message.text.as_deref().unwrap_or_default().to_lowercase();
        if !filters
            .keywords
            .iter()
            .any(|keyword| text.contains(&keyword.to_lowercase()))
        {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use teledesk_domain::{
        AccountId, ChatId, ForwardFilters, ForwardMapping, ForwardStrategy, MappingId,
        MappingStatus, Message, MessageId, MessageKind, UserId,
    };
    use time::OffsetDateTime;

    use super::*;

    fn message(text: &str, kind: MessageKind, sender: i64) -> Message {
        Message::new(
            MessageId(7),
            ChatId(-100),
            AccountId::new(),
            Some(UserId(sender)),
            kind,
            Some(text.to_owned()),
            OffsetDateTime::now_utc(),
        )
    }

    fn mapping(account_id: AccountId, filters: ForwardFilters) -> ForwardMapping {
        ForwardMapping {
            id: MappingId::new(),
            account_id,
            source_chat_id: ChatId(-100),
            target_chat_ids: vec![ChatId(-200), ChatId(-300)],
            status: MappingStatus::Enabled,
            strategy: ForwardStrategy::Native,
            filters,
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
        }
    }

    #[test]
    fn plans_all_targets_for_matching_mapping() {
        let message = message("hello", MessageKind::Text, 42);
        let mapping = mapping(message.account_id, ForwardFilters::default());
        let planner = ForwardPlanner::new();

        let plans = planner.plan(&message, &[mapping]);

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].target_chat_ids, vec![ChatId(-200), ChatId(-300)]);
    }

    #[test]
    fn filters_by_message_kind_and_keyword() {
        let filters = ForwardFilters {
            message_kinds: vec![MessageKind::Photo],
            keywords: vec!["促销".to_owned()],
            ..ForwardFilters::default()
        };
        let message = message("促销活动", MessageKind::Photo, 42);
        let mapping = mapping(message.account_id, filters);
        let planner = ForwardPlanner::new();

        assert_eq!(planner.plan(&message, &[mapping]).len(), 1);
    }

    #[test]
    fn skips_disabled_mapping_and_unrelated_chat() {
        let message = message("hello", MessageKind::Text, 42);
        let mut disabled = mapping(message.account_id, ForwardFilters::default());
        disabled.status = MappingStatus::Paused;
        let other_chat = {
            let mut mapping = mapping(message.account_id, ForwardFilters::default());
            mapping.source_chat_id = ChatId(-999);
            mapping
        };
        let planner = ForwardPlanner::new();

        assert!(planner.plan(&message, &[disabled, other_chat]).is_empty());
    }

    #[test]
    fn deduplicates_same_message_for_same_mapping() {
        let message = message("hello", MessageKind::Text, 42);
        let mapping = mapping(message.account_id, ForwardFilters::default());
        let planner = ForwardPlanner::new();

        assert_eq!(
            planner.plan(&message, std::slice::from_ref(&mapping)).len(),
            1
        );
        assert!(planner.plan(&message, &[mapping]).is_empty());
    }
}
