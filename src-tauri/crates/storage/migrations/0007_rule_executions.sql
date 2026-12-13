-- 自动化规则归属账号，并记录执行历史（阶段 5）。
--
-- 规则里的会话 ID 只在某个账号的上下文里成立，因此规则必须绑定账号；
-- 历史规则没有账号，保留为 NULL，读取时按「无归属」跳过。

ALTER TABLE automation_rules ADD COLUMN account_id TEXT;

CREATE INDEX IF NOT EXISTS idx_automation_rules_account
    ON automation_rules(account_id);

CREATE TABLE IF NOT EXISTS rule_executions (
    id           TEXT PRIMARY KEY,
    rule_id      TEXT NOT NULL,
    rule_name    TEXT NOT NULL,
    account_id   TEXT NOT NULL,
    chat_id      INTEGER NOT NULL,
    message_id   INTEGER NOT NULL,
    status       TEXT NOT NULL,
    detail       TEXT NOT NULL DEFAULT '',
    error        TEXT,
    triggered_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rule_executions_rule
    ON rule_executions(rule_id, triggered_at DESC);

CREATE INDEX IF NOT EXISTS idx_rule_executions_time
    ON rule_executions(triggered_at DESC);
