-- 阶段 4：转发尝试次数与幂等查询索引。
-- attempt 记录第几次尝试（从 1 开始）；去重查询按映射、源消息、目标会话查找成功记录。

ALTER TABLE forward_logs ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1;

CREATE INDEX IF NOT EXISTS idx_forward_logs_dedupe
    ON forward_logs(mapping_id, message_id, target_chat_id, status);
