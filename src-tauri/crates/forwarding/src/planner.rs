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
    /// 源消息；相册取组内最小消息 ID 作为代表。
    pub message_id: MessageId,
    /// 本次要转发的消息 ID；相册包含同组全部消息。
    pub message_ids: Vec<MessageId>,
    /// 相册标识；0 表示单条消息。
    pub media_album_id: i64,
    /// 目标会话。
    pub target_chat_ids: Vec<ChatId>,
    /// 转发策略。
    pub strategy: ForwardStrategy,
    /// 复制策略下的文本替换规则。
    pub replacements: Vec<ForwardReplacement>,
    /// 替换后是否删除空白行。
    pub cleanup_blank_lines: bool,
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
        self.plan_batch(std::slice::from_ref(message), mappings)
    }

    /// 计算一组消息（单条或相册）应产生的转发计划。
    ///
    /// 相册按一个整体匹配过滤条件并一次性转发，避免被拆成多条消息。
    #[must_use]
    pub fn plan_batch(
        &self,
        messages: &[Message],
        mappings: &[ForwardMapping],
    ) -> Vec<ForwardPlan> {
        let Some(first) = messages.first() else {
            return Vec::new();
        };
        let representative = messages
            .iter()
            .min_by_key(|message| message.id.0)
            .unwrap_or(first);
        let mut message_ids: Vec<MessageId> = messages.iter().map(|message| message.id).collect();
        message_ids.sort();

        let mut seen = self.seen();
        if seen.len() >= MAX_SEEN {
            seen.clear();
        }
        mappings
            .iter()
            .filter(|mapping| mapping.status == MappingStatus::Enabled)
            .filter(|mapping| mapping.account_id == first.account_id)
            .filter(|mapping| mapping.source_chat_id == first.chat_id)
            .filter(|mapping| !mapping.target_chat_ids.is_empty())
            .filter(|mapping| accepts(&mapping.filters, messages))
            .filter(|mapping| seen.insert((mapping.id, representative.id)))
            .map(|mapping| ForwardPlan {
                mapping_id: mapping.id,
                account_id: mapping.account_id,
                source_chat_id: mapping.source_chat_id,
                message_id: representative.id,
                message_ids: message_ids.clone(),
                media_album_id: representative.media_album_id,
                target_chat_ids: mapping.target_chat_ids.clone(),
                strategy: mapping.strategy,
                replacements: mapping.filters.replacements.clone(),
                cleanup_blank_lines: mapping.filters.cleanup_blank_lines,
            })
            .collect()
    }

    fn seen(&self) -> MutexGuard<'_, HashSet<(MappingId, MessageId)>> {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// 判断一组消息（单条或相册）是否满足过滤条件；空集合表示该维度不限制。
fn accepts(filters: &ForwardFilters, messages: &[Message]) -> bool {
    // 相册只要有一条媒体类型命中即整体通过。
    if !filters.message_kinds.is_empty()
        && !messages
            .iter()
            .any(|message| filters.message_kinds.contains(&message.kind))
    {
        return false;
    }

    let senders: Vec<_> = messages
        .iter()
        .filter_map(|message| message.sender_id)
        .collect();
    if senders
        .iter()
        .any(|sender_id| filters.excluded_sender_ids.contains(sender_id))
    {
        return false;
    }
    if !filters.included_sender_ids.is_empty()
        && !senders
            .iter()
            .all(|sender_id| filters.included_sender_ids.contains(sender_id))
    {
        return false;
    }

    if !filters.keywords.is_empty() {
        let text = messages
            .iter()
            .filter_map(|message| message.text.as_deref())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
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

    fn album_item(
        id: i64,
        kind: MessageKind,
        text: &str,
        album_id: i64,
        account_id: AccountId,
    ) -> Message {
        let mut message = Message::new(
            MessageId(id),
            ChatId(-100),
            account_id,
            Some(UserId(42)),
            kind,
            Some(text.to_owned()),
            OffsetDateTime::now_utc(),
        );
        message.media_album_id = album_id;
        message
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
    fn plans_album_as_single_batch() {
        let account = AccountId::new();
        let photo = album_item(10, MessageKind::Photo, "相册说明", 99, account);
        let video = album_item(11, MessageKind::Video, "", 99, account);
        let mapping = mapping(
            account,
            ForwardFilters {
                keywords: vec!["说明".to_owned()],
                message_kinds: vec![MessageKind::Photo],
                ..ForwardFilters::default()
            },
        );
        let planner = ForwardPlanner::new();

        let plans = planner.plan_batch(&[photo, video], &[mapping]);

        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].message_id, MessageId(10));
        assert_eq!(
            plans[0].message_ids,
            vec![MessageId(10), MessageId(11)],
            "相册应作为一个批次转发"
        );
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
