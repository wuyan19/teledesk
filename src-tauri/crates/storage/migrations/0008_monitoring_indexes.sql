-- 阶段 5：事件监控、日志检索与统计所需的查询索引。

CREATE INDEX IF NOT EXISTS idx_system_events_type_time
    ON system_events(event_type, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_system_events_account_time
    ON system_events(account_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_forward_logs_time
    ON forward_logs(attempted_at);

CREATE INDEX IF NOT EXISTS idx_messages_time
    ON messages(sent_at);
