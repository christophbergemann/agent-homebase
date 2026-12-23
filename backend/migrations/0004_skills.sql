ALTER TABLE sessions ADD COLUMN skills TEXT NOT NULL DEFAULT '[]';

CREATE TABLE IF NOT EXISTS skill_secrets (
    skill_name TEXT NOT NULL,
    env_name TEXT NOT NULL,
    ciphertext BLOB NOT NULL,
    nonce BLOB NOT NULL,
    hint TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    PRIMARY KEY (skill_name, env_name)
);
