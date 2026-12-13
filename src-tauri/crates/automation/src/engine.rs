//! 规则求值实现。

use teledesk_domain::{Action, AutomationRule, ChatId, Condition, Message, Trigger, UserId};

/// 规则求值上下文。
#[derive(Debug, Clone, Copy)]
pub struct EvaluationContext<'a> {
    /// 触发求值的消息。
    pub message: &'a Message,
    /// 会话标识。
    pub chat_id: ChatId,
    /// 发送者标识。
    pub sender_id: Option<UserId>,
}

impl<'a> EvaluationContext<'a> {
    /// 从消息构造上下文。
    #[must_use]
    pub fn from_message(message: &'a Message) -> Self {
        Self {
            message,
            chat_id: message.chat_id,
            sender_id: message.sender_id,
        }
    }
}

/// 求值结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evaluation {
    /// 是否命中。
    pub matched: bool,
    /// 命中后应执行的动作。
    pub actions: Vec<Action>,
}

/// 对单条规则求值。
#[must_use]
pub fn evaluate(rule: &AutomationRule, context: &EvaluationContext<'_>) -> Evaluation {
    let matched = rule.enabled
        && trigger_matches(&rule.trigger, context)
        && rule
            .conditions
            .iter()
            .all(|condition| condition_matches(condition, context));

    Evaluation {
        matched,
        actions: if matched {
            rule.actions.clone()
        } else {
            Vec::new()
        },
    }
}

fn trigger_matches(trigger: &Trigger, context: &EvaluationContext<'_>) -> bool {
    match trigger {
        Trigger::MessageReceived { chat_ids } => {
            chat_ids.is_empty() || chat_ids.contains(&context.chat_id)
        }
        // 定时触发器由调度器驱动，不在消息求值路径上判断。
        Trigger::Timer { .. } => false,
    }
}

fn condition_matches(condition: &Condition, context: &EvaluationContext<'_>) -> bool {
    match condition {
        Condition::KeywordAny { keywords } => keywords
            .iter()
            .any(|keyword| text_contains(context, keyword)),
        Condition::KeywordAll { keywords } => keywords
            .iter()
            .all(|keyword| text_contains(context, keyword)),
        Condition::MessageKindIn { kinds } => kinds.contains(&context.message.kind),
        Condition::ChatIn { chat_ids } => chat_ids.contains(&context.chat_id),
        Condition::SenderIn { user_ids } => context
            .sender_id
            .is_some_and(|sender_id| user_ids.contains(&sender_id)),
        Condition::Not { condition } => !condition_matches(condition, context),
        Condition::All { conditions } => conditions
            .iter()
            .all(|condition| condition_matches(condition, context)),
        Condition::Any { conditions } => conditions
            .iter()
            .any(|condition| condition_matches(condition, context)),
    }
}

fn text_contains(context: &EvaluationContext<'_>, keyword: &str) -> bool {
    let Some(text) = context.message.text.as_deref() else {
        return false;
    };
    text.to_lowercase().contains(&keyword.to_lowercase())
}

#[cfg(test)]
mod tests {
    use teledesk_domain::{
        AccountId, ChatId, Condition, Message, MessageId, MessageKind, RuleId, Trigger, UserId,
    };
    use time::OffsetDateTime;

    use super::*;

    fn message(text: Option<&str>, kind: MessageKind) -> Message {
        Message::new(
            MessageId(1),
            ChatId(-100),
            AccountId::new(),
            Some(UserId(42)),
            kind,
            text.map(ToOwned::to_owned),
            OffsetDateTime::now_utc(),
        )
    }

    fn rule(trigger: Trigger, conditions: Vec<Condition>) -> AutomationRule {
        AutomationRule {
            id: RuleId::new(),
            account_id: AccountId::new(),
            name: "测试规则".to_owned(),
            enabled: true,
            trigger,
            conditions,
            actions: vec![Action::ForwardTo {
                chat_ids: vec![ChatId(-200)],
            }],
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
        }
    }

    #[test]
    fn matches_keyword_case_insensitively() {
        let rule = rule(
            Trigger::MessageReceived {
                chat_ids: Vec::new(),
            },
            vec![Condition::KeywordAny {
                keywords: vec!["telegram".to_owned()],
            }],
        );
        let message = message(Some("Hello Telegram"), MessageKind::Text);
        let context = EvaluationContext::from_message(&message);

        let evaluation = evaluate(&rule, &context);

        assert!(evaluation.matched);
        assert_eq!(evaluation.actions.len(), 1);
    }

    #[test]
    fn rejects_unrelated_chat() {
        let rule = rule(
            Trigger::MessageReceived {
                chat_ids: vec![ChatId(-300)],
            },
            Vec::new(),
        );
        let message = message(Some("你好"), MessageKind::Text);
        let context = EvaluationContext::from_message(&message);

        assert!(!evaluate(&rule, &context).matched);
    }

    #[test]
    fn disabled_rule_never_matches() {
        let mut rule = rule(
            Trigger::MessageReceived {
                chat_ids: Vec::new(),
            },
            Vec::new(),
        );
        rule.enabled = false;
        let message = message(Some("你好"), MessageKind::Text);
        let context = EvaluationContext::from_message(&message);

        assert!(!evaluate(&rule, &context).matched);
    }

    #[test]
    fn combinator_conditions_work() {
        let rule = rule(
            Trigger::MessageReceived {
                chat_ids: Vec::new(),
            },
            vec![Condition::Any {
                conditions: vec![
                    Condition::MessageKindIn {
                        kinds: vec![MessageKind::Photo],
                    },
                    Condition::Not {
                        condition: Box::new(Condition::KeywordAny {
                            keywords: vec!["广告".to_owned()],
                        }),
                    },
                ],
            }],
        );
        let message = message(Some("正常文本"), MessageKind::Text);
        let context = EvaluationContext::from_message(&message);

        assert!(evaluate(&rule, &context).matched);
    }
}
