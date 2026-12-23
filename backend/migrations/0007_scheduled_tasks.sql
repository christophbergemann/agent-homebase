CREATE TABLE IF NOT EXISTS scheduled_tasks (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    prompt TEXT NOT NULL,
    skills TEXT NOT NULL DEFAULT '[]',
    schedule_kind TEXT NOT NULL,
    interval_minutes INTEGER,
    at_time TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    telegram_mode TEXT NOT NULL DEFAULT 'off',
    telegram_focus TEXT NOT NULL DEFAULT '',
    session_id TEXT,
    next_run_at TEXT,
    last_run_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_scheduled_due
    ON scheduled_tasks(enabled, next_run_at);

CREATE TABLE IF NOT EXISTS telegram_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    bot_token_ciphertext BLOB NOT NULL,
    bot_token_nonce BLOB NOT NULL,
    bot_token_hint TEXT NOT NULL DEFAULT '',
    chat_id TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

ALTER TABLE sessions ADD COLUMN origin TEXT NOT NULL DEFAULT 'user';
ALTER TABLE runs ADD COLUMN priority INTEGER NOT NULL DEFAULT 0;
ALTER TABLE runs ADD COLUMN scheduled_task_id TEXT;

CREATE INDEX IF NOT EXISTS idx_runs_scheduled ON runs(scheduled_task_id);
