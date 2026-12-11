-- 阶段 4 修正：识别 Telegram 相册（媒体组），转发时按组一次性提交。
-- media_album_id 为 TDLib 原始值，0 表示不属于相册。

ALTER TABLE messages ADD COLUMN media_album_id INTEGER NOT NULL DEFAULT 0;

ALTER TABLE forward_logs ADD COLUMN media_album_id INTEGER NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS idx_forward_logs_album
    ON forward_logs(mapping_id, source_chat_id, media_album_id, target_chat_id, status);
