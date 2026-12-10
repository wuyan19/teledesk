-- Teledesk 业务数据库初始结构（docs/Architecture.md 第 8 章）。
-- 约定：时间列统一为 Unix 毫秒（INTEGER）；复杂结构以 JSON 文本保存。
-- TDLib 自身的数据库独立存放于账号目录，不在此库中。

CREATE TABLE IF NOT EXISTS accounts (
    id               TEXT PRIMARY KEY,
    telegram_user_id INTEGER,
    phone            TEXT NOT NULL,
    display_name     TEXT NOT NULL,
    username         TEXT,
    status           TEXT NOT NULL,
    authorized       INTEGER NOT NULL DEFAULT 0,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_accounts_phone ON accounts(phone);

CREATE TABLE IF NOT EXISTS account_sessions (
    account_id          TEXT PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    data_dir            TEXT NOT NULL,
    session_fingerprint TEXT,
    last_connected_at   INTEGER,
    updated_at          INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chats (
    account_id   TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    chat_id      INTEGER NOT NULL,
    kind         TEXT NOT NULL,
    raw_kind     TEXT NOT NULL,
    title        TEXT NOT NULL,
    username     TEXT,
    unread_count INTEGER NOT NULL DEFAULT 0,
    pinned       INTEGER NOT NULL DEFAULT 0,
    archived     INTEGER NOT NULL DEFAULT 0,
    updated_at   INTEGER NOT NULL,
    PRIMARY KEY (account_id, chat_id)
);

CREATE INDEX IF NOT EXISTS idx_chats_account_kind ON chats(account_id, kind);

CREATE TABLE IF NOT EXISTS contacts (
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    user_id    INTEGER NOT NULL,
    first_name TEXT NOT NULL,
    last_name  TEXT,
    username   TEXT,
    phone      TEXT,
    note       TEXT,
    local_tags TEXT NOT NULL DEFAULT '[]',
    synced_at  INTEGER,
    PRIMARY KEY (account_id, user_id)
);

CREATE TABLE IF NOT EXISTS messages (
    account_id TEXT NOT NULL,
    chat_id    INTEGER NOT NULL,
    message_id INTEGER NOT NULL,
    sender_id  INTEGER,
    kind       TEXT NOT NULL,
    text       TEXT,
    sent_at    INTEGER NOT NULL,
    PRIMARY KEY (account_id, chat_id, message_id)
);

CREATE INDEX IF NOT EXISTS idx_messages_chat_time
    ON messages(account_id, chat_id, sent_at DESC);

CREATE TABLE IF NOT EXISTS forward_mappings (
    id               TEXT PRIMARY KEY,
    account_id       TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    source_chat_id   INTEGER NOT NULL,
    target_chat_ids  TEXT NOT NULL,
    status           TEXT NOT NULL,
    strategy         TEXT NOT NULL,
    filters          TEXT NOT NULL,
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_forward_mappings_account
    ON forward_mappings(account_id, status);

-- 细粒度转发规则（关键词、发送者等），阶段 4 启用。
CREATE TABLE IF NOT EXISTS forward_rules (
    id         TEXT PRIMARY KEY,
    mapping_id TEXT NOT NULL REFERENCES forward_mappings(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    value      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS forward_logs (
    id              TEXT PRIMARY KEY,
    mapping_id      TEXT NOT NULL,
    account_id      TEXT NOT NULL,
    source_chat_id  INTEGER NOT NULL,
    message_id      INTEGER NOT NULL,
    target_chat_id  INTEGER NOT NULL,
    status          TEXT NOT NULL,
    error           TEXT,
    attempted_at    INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_forward_logs_mapping
    ON forward_logs(mapping_id, attempted_at DESC);

CREATE TABLE IF NOT EXISTS automation_rules (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    enabled    INTEGER NOT NULL DEFAULT 1,
    definition TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS scheduled_tasks (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    task_type   TEXT NOT NULL,
    schedule    TEXT NOT NULL,
    status      TEXT NOT NULL,
    last_run_at INTEGER,
    next_run_at INTEGER,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS task_executions (
    id          TEXT PRIMARY KEY,
    task_id     TEXT NOT NULL REFERENCES scheduled_tasks(id) ON DELETE CASCADE,
    started_at  INTEGER NOT NULL,
    finished_at INTEGER,
    status      TEXT NOT NULL,
    error       TEXT
);

CREATE INDEX IF NOT EXISTS idx_task_executions_task
    ON task_executions(task_id, started_at DESC);

CREATE TABLE IF NOT EXISTS app_settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS system_events (
    event_id   TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    version    INTEGER NOT NULL,
    account_id TEXT,
    payload    TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_system_events_time
    ON system_events(created_at DESC);
