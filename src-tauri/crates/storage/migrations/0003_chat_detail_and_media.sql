-- 阶段 3：会话详情与消息媒体元数据。
-- chats 增加简介与成员数（来自 getSupergroupFullInfo / getBasicGroupFullInfo）。
-- messages 增加媒体元数据 JSON（文件名、大小、时长、尺寸、缩略图文件 ID 等）。

ALTER TABLE chats ADD COLUMN description TEXT;
ALTER TABLE chats ADD COLUMN member_count INTEGER;

ALTER TABLE messages ADD COLUMN media TEXT;
