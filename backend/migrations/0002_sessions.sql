CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL DEFAULT '',
    workspace_path TEXT NOT NULL,
    state_path TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

ALTER TABLE runs ADD COLUMN session_id TEXT;
ALTER TABLE runs ADD COLUMN turn_index INTEGER;

CREATE INDEX IF NOT EXISTS idx_sessions_updated ON sessions(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_runs_session_turn ON runs(session_id, turn_index);
CREATE UNIQUE INDEX IF NOT EXISTS idx_runs_session_turn_unique
    ON runs(session_id, turn_index)
    WHERE session_id IS NOT NULL;
