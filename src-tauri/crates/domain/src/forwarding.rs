//! 消息转发领域模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AccountId, ChatId, MappingId, MessageEntity, MessageEntityKind, MessageId, MessageKind, UserId,
};

/// 转发映射：一个源会话到一组目标会话。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardMapping {
    /// 映射标识。
    pub id: MappingId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 目标会话，一个映射可以有多个目标。
    pub target_chat_ids: Vec<ChatId>,
    /// 启停状态。
    pub status: MappingStatus,
    /// 转发策略。
    pub strategy: ForwardStrategy,
    /// 过滤条件。
    pub filters: ForwardFilters,
    /// 创建时间。
    #[serde(with = "crate::timestamp")]
    pub created_at: OffsetDateTime,
    /// 最近更新时间。
    #[serde(with = "crate::timestamp")]
    pub updated_at: OffsetDateTime,
}

/// 映射启停状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingStatus {
    /// 启用。
    #[default]
    Enabled,
    /// 暂停。
    Paused,
}

/// 转发策略。
///
/// 原生转发和复制内容后重新发送是不同操作，必须保留 Telegram 消息属性与来源
/// 信息（架构 10.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardStrategy {
    /// 原生转发，保留来源信息。
    #[default]
    Native,
    /// 复制内容后重新发送。
    Copy,
}

/// 消息过滤条件；空集合表示该维度不限制。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForwardFilters {
    /// 允许的消息类型。
    pub message_kinds: Vec<MessageKind>,
    /// 关键词，命中任意一个即通过；大小写不敏感。
    pub keywords: Vec<String>,
    /// 排除的发送者。
    pub excluded_sender_ids: Vec<UserId>,
    /// 仅允许的发送者。
    pub included_sender_ids: Vec<UserId>,
    /// 文本替换规则。
    pub replacements: Vec<ForwardReplacement>,
    /// 替换后是否删除空白行并修剪首尾空白。
    pub cleanup_blank_lines: bool,
}

/// 复制转发时的文本替换规则。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ForwardReplacement {
    /// 被替换的可见文本；空字符串表示不替换可见文本。
    #[serde(default)]
    pub from: String,
    /// 替换后的可见文本；正则模式支持 `$1`、`${name}` 捕获组引用。
    #[serde(default)]
    pub to: String,
    /// 是否把 `from` 当作正则表达式。
    #[serde(default)]
    pub use_regex: bool,
    /// 被替换的链接目标地址；空字符串表示不替换链接目标。
    #[serde(default)]
    pub url_from: String,
    /// 替换后的链接目标地址。
    #[serde(default)]
    pub url_to: String,
    /// 是否把 `url_from` 当作正则表达式。
    #[serde(default)]
    pub url_use_regex: bool,
}

impl ForwardReplacement {
    /// 校验规则；返回给用户的错误文本。
    pub fn validate(&self) -> Result<(), String> {
        if self.from.trim().is_empty() && self.url_from.trim().is_empty() {
            return Err("替换规则至少需要填写可见文本或链接地址".to_owned());
        }
        if self.use_regex && !self.from.is_empty() {
            regex::Regex::new(&self.from)
                .map_err(|error| format!("可见文本正则无效「{}」: {error}", self.from))?;
        }
        if !self.url_from.is_empty() {
            // url_to 允许为空：表示把匹配到的链接从文本/实体中移除。
            if self.url_use_regex {
                regex::Regex::new(&self.url_from)
                    .map_err(|error| format!("链接正则无效「{}」: {error}", self.url_from))?;
            }
        }
        Ok(())
    }

    /// 对单条文本应用当前规则（不处理链接实体）。
    #[must_use]
    pub fn apply(&self, text: &str) -> String {
        if self.from.is_empty() {
            return text.to_owned();
        }
        if self.use_regex {
            return match regex::Regex::new(&self.from) {
                Ok(pattern) => pattern.replace_all(text, self.to.as_str()).into_owned(),
                // 保存时已校验；运行期兜底避免一条坏规则中断整次转发。
                Err(_) => text.to_owned(),
            };
        }
        text.replace(&self.from, &self.to)
    }

    /// 替换一个链接目标；没有命中时返回原值。
    #[must_use]
    pub fn apply_url(&self, url: &str) -> String {
        if self.url_from.is_empty() {
            return url.to_owned();
        }
        // url_to 为空是合法配置：表示移除匹配到的链接。
        if self.url_use_regex {
            return match regex::Regex::new(&self.url_from) {
                Ok(pattern) => pattern.replace_all(url, self.url_to.as_str()).into_owned(),
                Err(_) => url.to_owned(),
            };
        }
        url.replace(&self.url_from, &self.url_to)
    }
}

impl ForwardFilters {
    /// 按顺序应用文本替换；没有命中时原样返回。
    #[must_use]
    pub fn apply_replacements(&self, text: &str) -> String {
        apply_replacements(text, &self.replacements)
    }
}

/// 删除空白行并修剪首尾空白，同时调整实体偏移。
#[must_use]
pub fn trim_blank_lines(text: &str, entities: &[MessageEntity]) -> (String, Vec<MessageEntity>) {
    let mut result = text.to_owned();
    let mut current_entities = entities.to_vec();

    // 找出所有只含空白字符的行（含行尾换行），从右往左删除。
    let mut ranges = Vec::new();
    let mut line_start = 0;
    while line_start < result.len() {
        let line_end = result[line_start..]
            .find('\n')
            .map(|index| line_start + index)
            .unwrap_or(result.len());
        let next = if line_end < result.len() {
            line_end + 1
        } else {
            line_end
        };
        if result[line_start..line_end].trim().is_empty() {
            ranges.push((line_start, next));
        }
        if line_end >= result.len() {
            break;
        }
        line_start = line_end + 1;
    }
    for (start, end) in ranges.into_iter().rev() {
        remove_range(&mut result, &mut current_entities, start, end);
    }

    // 修剪首尾空白（空白行删除后仍可能残留行尾换行或缩进）。
    let trimmed_start = result.len() - result.trim_start().len();
    let trimmed_end = result.trim_end().len();
    let original_len = result.len();
    if trimmed_end < original_len {
        remove_range(
            &mut result,
            &mut current_entities,
            trimmed_end,
            original_len,
        );
    }
    if trimmed_start > 0 {
        remove_range(&mut result, &mut current_entities, 0, trimmed_start);
    }

    let text_len = utf16_len(&result);
    current_entities
        .retain(|entity| entity.length > 0 && entity.offset < text_len && entity.end() <= text_len);
    (result, current_entities)
}

/// 删除一段文本并调整实体区间；调用方需从右往左处理多段。
fn remove_range(text: &mut String, entities: &mut [MessageEntity], start: usize, end: usize) {
    if start >= end {
        return;
    }
    let match_start = utf16_index(text, start);
    let match_end = utf16_index(text, end);
    let delta = -i64::from(match_end.saturating_sub(match_start));
    for entity in entities.iter_mut() {
        adjust_entity(entity, match_start, match_end, 0, delta);
    }
    text.replace_range(start..end, "");
}

/// 按顺序应用一组替换规则（字面量或正则）。
#[must_use]
pub fn apply_replacements(text: &str, replacements: &[ForwardReplacement]) -> String {
    apply_replacements_with_entities(text, &[], replacements).0
}

/// 同时替换可见文本与链接目标，并维护实体的 UTF-16 偏移。
///
/// 返回替换后的文本与调整后的实体；隐藏链接（`TextUrl`）的地址会按
/// `url_from` / `url_to` 改写，可见文字的替换会同步移动实体范围。
#[must_use]
pub fn apply_replacements_with_entities(
    text: &str,
    entities: &[MessageEntity],
    replacements: &[ForwardReplacement],
) -> (String, Vec<MessageEntity>) {
    let mut current = text.to_owned();
    let mut current_entities = entities.to_vec();

    for replacement in replacements {
        if !replacement.from.is_empty() {
            current = replace_text(
                &current,
                &mut current_entities,
                &replacement.from,
                &replacement.to,
                replacement.use_regex,
            );
        }
        if !replacement.url_from.is_empty() {
            replace_url_targets(&mut current, &mut current_entities, replacement);
        }

        // 删除文本/链接后移除零长度或越界实体；否则编辑时会携带非法区间。
        let text_len = utf16_len(&current);
        current_entities.retain(|entity| {
            entity.length > 0 && entity.offset < text_len && entity.end() <= text_len
        });
    }

    (current, current_entities)
}

/// 替换文本并调整实体区间。
fn replace_text(
    text: &str,
    entities: &mut [MessageEntity],
    pattern: &str,
    replacement: &str,
    use_regex: bool,
) -> String {
    let mut matches: Vec<(usize, usize, String)> = Vec::new();
    if use_regex {
        let Ok(regex) = regex::Regex::new(pattern) else {
            return text.to_owned();
        };
        for captures in regex.captures_iter(text) {
            let Some(found) = captures.get(0) else {
                continue;
            };
            let mut expanded = String::new();
            captures.expand(replacement, &mut expanded);
            matches.push((found.start(), found.end(), expanded));
        }
    } else {
        for (start, found) in text.match_indices(pattern) {
            matches.push((start, start + found.len(), replacement.to_owned()));
        }
    }
    if matches.is_empty() {
        return text.to_owned();
    }

    let mut result = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end, expanded) in &matches {
        result.push_str(&text[last..*start]);
        result.push_str(expanded);
        last = *end;
    }
    result.push_str(&text[last..]);

    // 从右往左调整，避免右侧替换影响左侧匹配的坐标。
    for (start, end, expanded) in matches.iter().rev() {
        let match_start = utf16_index(text, *start);
        let match_end = utf16_index(text, *end);
        let replacement_len = utf16_len(expanded);
        let delta = replacement_len as i64 - (match_end - match_start) as i64;
        for entity in entities.iter_mut() {
            adjust_entity(entity, match_start, match_end, replacement_len, delta);
        }
    }

    result
}

/// 调整一个实体在文本替换后的区间。
fn adjust_entity(
    entity: &mut MessageEntity,
    match_start: u32,
    match_end: u32,
    replacement_len: u32,
    delta: i64,
) {
    let start = entity.offset;
    let end = entity.end();
    if end <= match_start {
        return;
    }
    if start >= match_end {
        entity.offset = shift(start, delta);
        return;
    }

    let new_start = if start <= match_start {
        start
    } else {
        match_start
    };
    let new_end = if end >= match_end {
        shift(end, delta)
    } else {
        match_start.saturating_add(replacement_len)
    };
    entity.offset = new_start;
    entity.length = new_end.saturating_sub(new_start);
}

fn shift(value: u32, delta: i64) -> u32 {
    let shifted = i64::from(value) + delta;
    u32::try_from(shifted.max(0)).unwrap_or(u32::MAX)
}

/// 改写链接目标：隐藏链接改 entity.url，裸 URL 改可见文本。
fn replace_url_targets(
    text: &mut String,
    entities: &mut [MessageEntity],
    replacement: &ForwardReplacement,
) {
    // 隐藏链接：目标地址不在文本里，直接改 entity；新地址为空表示移除链接。
    for entity in entities.iter_mut() {
        let mut remove = false;
        if let MessageEntityKind::TextUrl { url } = &mut entity.kind {
            let updated = apply_url_rule(url, replacement);
            if replacement.url_to.is_empty() {
                remove = updated != *url;
            } else {
                *url = updated;
            }
        }
        if remove {
            entity.length = 0;
        }
    }

    // 裸 URL：可见文本就是地址，替换文本并同步调整实体。
    let mut bare_urls: Vec<usize> = entities
        .iter()
        .enumerate()
        .filter(|(_, entity)| matches!(entity.kind, MessageEntityKind::Url))
        .map(|(index, _)| index)
        .collect();
    bare_urls.sort_unstable();

    // 从右往左替换，避免前面的替换影响后面的偏移。
    for index in bare_urls.into_iter().rev() {
        let entity = entities[index].clone();
        let Some((start, end)) = byte_range(text, entity.offset, entity.length) else {
            continue;
        };
        let original = &text[start..end];
        let updated = apply_url_rule(original, replacement);
        if updated == original {
            continue;
        }

        let match_start = utf16_index(text, start);
        let match_end = utf16_index(text, end);
        let replacement_len = utf16_len(&updated);
        let delta = replacement_len as i64 - (match_end - match_start) as i64;
        for item in entities.iter_mut() {
            adjust_entity(item, match_start, match_end, replacement_len, delta);
        }
        text.replace_range(start..end, &updated);
    }
}

fn apply_url_rule(url: &str, replacement: &ForwardReplacement) -> String {
    if replacement.url_use_regex {
        match regex::Regex::new(&replacement.url_from) {
            Ok(regex) => regex
                .replace_all(url, replacement.url_to.as_str())
                .into_owned(),
            Err(_) => url.to_owned(),
        }
    } else {
        url.replace(&replacement.url_from, &replacement.url_to)
    }
}

/// 把 UTF-16 的 offset/length 转成字节区间。
fn byte_range(text: &str, offset: u32, length: u32) -> Option<(usize, usize)> {
    let start = byte_index(text, offset)?;
    let end = byte_index(text, offset.saturating_add(length))?;
    Some((start, end))
}

fn byte_index(text: &str, target: u32) -> Option<usize> {
    let mut utf16 = 0_u32;
    for (byte, character) in text.char_indices() {
        if utf16 == target {
            return Some(byte);
        }
        utf16 = utf16.saturating_add(character.len_utf16() as u32);
        if utf16 > target {
            return None;
        }
    }
    (utf16 == target).then_some(text.len())
}

fn utf16_len(value: &str) -> u32 {
    u32::try_from(value.encode_utf16().count()).unwrap_or(u32::MAX)
}

fn utf16_index(text: &str, byte_index: usize) -> u32 {
    utf16_len(&text[..byte_index])
}

/// 一次转发尝试的记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardLog {
    /// 记录标识。
    pub id: Uuid,
    /// 所属映射。
    pub mapping_id: MappingId,
    /// 所属账号。
    pub account_id: AccountId,
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 源消息；相册取组内最小消息 ID 作为代表。
    pub message_id: MessageId,
    /// 相册（媒体组）标识；0 表示单条消息。
    #[serde(default)]
    pub media_album_id: i64,
    /// 目标会话。
    pub target_chat_id: ChatId,
    /// 执行结果。
    pub status: ForwardStatus,
    /// 第几次尝试，从 1 开始。
    pub attempt: u32,
    /// 失败原因。
    pub error: Option<String>,
    /// 尝试时间。
    #[serde(with = "crate::timestamp")]
    pub attempted_at: OffsetDateTime,
}

/// 转发执行结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForwardStatus {
    /// 成功。
    Succeeded,
    /// 失败。
    Failed,
    /// 被规则跳过。
    Skipped,
    /// 判定为重复消息。
    Duplicate,
}

/// Telegram Adapter 的转发请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardRequest {
    /// 源会话。
    pub source_chat_id: ChatId,
    /// 待转发的消息。
    pub message_ids: Vec<MessageId>,
    /// 目标会话。
    pub target_chat_ids: Vec<ChatId>,
    /// 转发策略。
    pub strategy: ForwardStrategy,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_rule(from: &str, to: &str, use_regex: bool) -> ForwardReplacement {
        ForwardReplacement {
            from: from.to_owned(),
            to: to.to_owned(),
            use_regex,
            ..ForwardReplacement::default()
        }
    }

    fn link_rule(from: &str, to: &str, use_regex: bool) -> ForwardReplacement {
        ForwardReplacement {
            url_from: from.to_owned(),
            url_to: to.to_owned(),
            url_use_regex: use_regex,
            ..ForwardReplacement::default()
        }
    }

    fn both_rule(
        text_from: &str,
        text_to: &str,
        url_from: &str,
        url_to: &str,
    ) -> ForwardReplacement {
        ForwardReplacement {
            from: text_from.to_owned(),
            to: text_to.to_owned(),
            url_from: url_from.to_owned(),
            url_to: url_to.to_owned(),
            url_use_regex: true,
            ..ForwardReplacement::default()
        }
    }

    fn hidden_link(offset: u32, length: u32, url: &str) -> MessageEntity {
        MessageEntity {
            offset,
            length,
            kind: MessageEntityKind::TextUrl {
                url: url.to_owned(),
            },
        }
    }

    #[test]
    fn deserializes_legacy_filters_without_replacements() {
        let filters: ForwardFilters = serde_json::from_str(
            r#"{"messageKinds":["text"],"keywords":["促销"],"excludedSenderIds":[],"includedSenderIds":[]}"#,
        )
        .expect("旧配置应可反序列化");

        assert_eq!(filters.message_kinds, vec![MessageKind::Text]);
        assert!(filters.replacements.is_empty());
    }

    #[test]
    fn applies_literal_replacements_in_order() {
        let filters = ForwardFilters {
            replacements: vec![
                text_rule("广告", "推广", false),
                text_rule("推广", "活动", false),
            ],
            ..ForwardFilters::default()
        };

        assert_eq!(filters.apply_replacements("这是广告"), "这是活动");
        assert_eq!(filters.apply_replacements("无关内容"), "无关内容");
    }

    #[test]
    fn applies_regex_with_capture_groups() {
        let replacements = vec![
            text_rule(
                r"(?i)https?://t\.me/[A-Za-z0-9_]+",
                "https://example.com",
                true,
            ),
            text_rule(r"1[3-9]\d{9}", "13800000000", true),
            text_rule(r"编号[:：]\s*(\w+)", "编号-$1", true),
        ];

        let text = "联系 13812345678，链接 https://t.me/demo，编号：A1203092";
        assert_eq!(
            apply_replacements(text, &replacements),
            "联系 13800000000，链接 https://example.com，编号-A1203092"
        );
    }

    #[test]
    fn replaces_hidden_link_target_only() {
        let text = "点击领取";
        let entities = vec![hidden_link(0, 4, "https://t.me/example?start=A000001")];
        let replacements = vec![link_rule("A000001", "MY001", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "点击领取");
        assert_eq!(
            updated_entities[0].kind,
            MessageEntityKind::TextUrl {
                url: "https://t.me/example?start=MY001".to_owned()
            }
        );
    }

    #[test]
    fn trims_blank_lines_and_keeps_entity_offsets() {
        let text = "A\n\nB链接\n";
        let entities = vec![hidden_link(4, 2, "https://t.me/example")];

        let (updated, updated_entities) = trim_blank_lines(text, &entities);

        assert_eq!(updated, "A\nB链接");
        assert_eq!(updated_entities[0].offset, 3);
        assert_eq!(updated_entities[0].length, 2);
    }

    #[test]
    fn trim_blank_lines_works_after_link_deletion() {
        let text = "查看\n\nhttps://t.me/xhcxfbot\n\n说明";
        let url = "https://t.me/xhcxfbot";
        let offset = utf16_index(text, text.find(url).expect("应包含链接"));
        let entities = vec![MessageEntity {
            offset,
            length: url.encode_utf16().count() as u32,
            kind: MessageEntityKind::Url,
        }];

        let (deleted, deleted_entities) =
            apply_replacements_with_entities(text, &entities, &[text_rule(url, "", false)]);
        let (updated, updated_entities) = trim_blank_lines(&deleted, &deleted_entities);

        assert_eq!(updated, "查看\n说明");
        assert!(
            updated_entities.is_empty(),
            "删除后仍残留实体: {updated_entities:?}"
        );
    }

    #[test]
    fn removes_hidden_link_without_changing_visible_text() {
        let text = "点击领取";
        let entities = vec![hidden_link(0, 4, "https://t.me/xhcxfbot?start=A000001")];
        let replacements = vec![link_rule("https://t.me/xhcxfbot?start=A000001", "", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "点击领取");
        assert!(updated_entities.is_empty(), "链接实体应被移除");
    }

    #[test]
    fn removes_bare_url_text_and_entity() {
        let text = "查看 https://t.me/xhcxfbot 获取";
        let url = "https://t.me/xhcxfbot";
        let offset = utf16_index(text, text.find(url).expect("应包含链接"));
        let entities = vec![MessageEntity {
            offset,
            length: url.encode_utf16().count() as u32,
            kind: MessageEntityKind::Url,
        }];
        let replacements = vec![text_rule(url, "", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "查看  获取");
        assert!(updated_entities.is_empty(), "零长度实体应被清理");
    }

    #[test]
    fn replaces_bare_url_text() {
        let text = "https://t.me/xhcxfbot?start=A000001";
        let length = text.encode_utf16().count() as u32;
        let entities = vec![MessageEntity {
            offset: 0,
            length,
            kind: MessageEntityKind::Url,
        }];
        let replacements = vec![link_rule("xhcxfbot", "examplebot", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "https://t.me/examplebot?start=A000001");
        assert_eq!(updated_entities[0].offset, 0);
        assert_eq!(
            updated_entities[0].length,
            updated.encode_utf16().count() as u32
        );
        assert_eq!(updated_entities[0].kind, MessageEntityKind::Url);
    }

    #[test]
    fn replaces_visible_text_and_link_target_together() {
        let text = "点击领取";
        let entities = vec![hidden_link(0, 4, "https://t.me/example?start=A000001")];
        let replacements = vec![both_rule(
            "点击领取",
            "立即查看",
            r"start=A\d+",
            "start=MY001",
        )];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "立即查看");
        assert_eq!(updated_entities[0].offset, 0);
        assert_eq!(updated_entities[0].length, 4);
        assert_eq!(
            updated_entities[0].kind,
            MessageEntityKind::TextUrl {
                url: "https://t.me/example?start=MY001".to_owned()
            }
        );
    }

    #[test]
    fn shifts_entity_offsets_when_text_before_it_changes() {
        // 文本："A链接"，实体覆盖"链接"（UTF-16 偏移 1，长度 2）。
        let text = "A链接";
        let entities = vec![hidden_link(1, 2, "https://t.me/example")];
        let replacements = vec![text_rule("A", "长前缀", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "长前缀链接");
        assert_eq!(updated_entities[0].offset, 3);
        assert_eq!(updated_entities[0].length, 2);
    }

    #[test]
    fn grows_entity_when_replacement_inside_link_text() {
        let text = "点击领取";
        let entities = vec![hidden_link(0, 4, "https://t.me/example")];
        let replacements = vec![text_rule("点击", "立即点击查看", false)];

        let (updated, updated_entities) =
            apply_replacements_with_entities(text, &entities, &replacements);

        assert_eq!(updated, "立即点击查看领取");
        assert_eq!(updated_entities[0].offset, 0);
        assert_eq!(updated_entities[0].length, 8);
    }

    #[test]
    fn rejects_invalid_or_empty_rules() {
        assert!(
            text_rule("(", "x", true).validate().is_err(),
            "非法文本正则应被拒绝"
        );
        assert!(
            text_rule("  ", "x", false).validate().is_err(),
            "空规则应被拒绝"
        );
        assert!(
            link_rule("(", "https://x", true).validate().is_err(),
            "非法链接正则应被拒绝"
        );
        assert!(
            link_rule("A", "", false).validate().is_ok(),
            "链接新地址为空表示移除链接，应允许"
        );
        assert!(text_rule("+86", "86", false).validate().is_ok());
    }

    #[test]
    fn deserializes_legacy_replacements_without_new_fields() {
        let filters: ForwardFilters =
            serde_json::from_str(r#"{"replacements":[{"from":"旧","to":"新"}]}"#)
                .expect("旧配置应可反序列化");

        let replacement = &filters.replacements[0];
        assert!(!replacement.use_regex);
        assert!(replacement.url_from.is_empty());
        assert!(replacement.url_to.is_empty());
        assert!(!replacement.url_use_regex);
    }
}
