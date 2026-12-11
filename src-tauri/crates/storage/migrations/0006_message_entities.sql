-- 阶段 4 修正：消息文本实体（链接、手机号、格式等）。
-- 以 JSON 保存 offset/length/type；偏移遵循 TDLib 的 UTF-16 代码单元。

ALTER TABLE messages ADD COLUMN entities TEXT;
