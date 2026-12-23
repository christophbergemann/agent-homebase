CREATE TABLE IF NOT EXISTS queue_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL UNIQUE REFERENCES runs(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL,
    enqueued_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_queue_entries_order
    ON queue_entries(enqueued_at ASC, id ASC);
CREATE INDEX IF NOT EXISTS idx_queue_entries_session
    ON queue_entries(session_id);

CREATE TABLE IF NOT EXISTS scheduler_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    paused INTEGER NOT NULL DEFAULT 0,
    max_parallelism INTEGER NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TRIGGER IF NOT EXISTS enforce_one_active_turn
BEFORE INSERT ON runs
WHEN NEW.session_id IS NOT NULL
    AND NEW.status NOT IN ('succeeded', 'failed', 'cancelled')
    AND EXISTS (
        SELECT 1 FROM runs
        WHERE session_id = NEW.session_id
          AND status NOT IN ('succeeded', 'failed', 'cancelled')
    )
BEGIN
    SELECT RAISE(ABORT, 'session already has an active or queued turn');
END;
