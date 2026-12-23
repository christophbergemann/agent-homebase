CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    instructions TEXT NOT NULL,
    skills TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

ALTER TABLE sessions ADD COLUMN task_id TEXT;
ALTER TABLE sessions ADD COLUMN task_name TEXT NOT NULL DEFAULT '';
ALTER TABLE sessions ADD COLUMN task_instructions TEXT NOT NULL DEFAULT '';

ALTER TABLE runs ADD COLUMN user_prompt TEXT;

CREATE INDEX IF NOT EXISTS idx_tasks_updated ON tasks(updated_at DESC);
