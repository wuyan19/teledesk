//! 事件监控与运行统计使用的查询模型。

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::AccountId;

/// 事件查询条件。空字段表示不限制；`limit` 由调用方限制在合理范围内。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EventFilter {
    /// 事件类型白名单；空表示全部类型。
    pub event_types: Vec<String>,
    /// 相关账号。
    pub account_id: Option<AccountId>,
    /// 关键词；同时匹配事件类型与负载文本，大小写不敏感。
    pub keyword: Option<String>,
    /// 起始时间（含）。
    #[serde(with = "crate::timestamp::option")]
    pub since: Option<OffsetDateTime>,
    /// 结束时间（含）。
    #[serde(with = "crate::timestamp::option")]
    pub until: Option<OffsetDateTime>,
    /// 最多返回条数。
    pub limit: u32,
}

impl Default for EventFilter {
    fn default() -> Self {
        Self {
            event_types: Vec::new(),
            account_id: None,
            keyword: None,
            since: None,
            until: None,
            limit: 200,
        }
    }
}

/// 转发投递统计（按状态计数）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardStats {
    /// 成功投递次数。
    pub succeeded: u64,
    /// 失败次数。
    pub failed: u64,
    /// 去重跳过次数。
    pub duplicate: u64,
    /// 过滤跳过次数。
    pub skipped: u64,
}

impl ForwardStats {
    /// 成功占成功与失败之和的比例（0–1）；没有投递记录时为 0。
    #[must_use]
    pub fn success_rate(&self) -> f64 {
        let attempts = self.succeeded + self.failed;
        if attempts == 0 {
            0.0
        } else {
            self.succeeded as f64 / attempts as f64
        }
    }
}
