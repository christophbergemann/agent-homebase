use std::collections::HashMap;
use std::fs;
use std::path::Path;

use chrono::{SecondsFormat, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::config::Config;
use crate::models::{
    Artifact, ProviderSettingsRow, QueueEntryRow, Run, RunEvent, RunStatus, ScheduledTaskRow,
    SchedulerStateRow, Session, SessionListRow, SkillSecretRow, Task, TelegramSettingsRow,
};

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

const RUN_COLUMNS: &str = "id, prompt, user_prompt, model, priority, scheduled_task_id, status, \
     container_id, exit_code, error, workspace_path, output_path, log_path, created_at, \
     started_at, finished_at, session_id, turn_index";

#[cfg(test)]
pub async fn insert_run(pool: &SqlitePool, run: &Run) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO runs (id, prompt, user_prompt, model, priority, scheduled_task_id, status, \
         container_id, exit_code, error, workspace_path, output_path, log_path, created_at, \
         started_at, finished_at, session_id, turn_index) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&run.id)
    .bind(&run.prompt)
    .bind(&run.user_prompt)
    .bind(&run.model)
    .bind(run.priority)
    .bind(&run.scheduled_task_id)
    .bind(run.status)
    .bind(&run.container_id)
    .bind(run.exit_code)
    .bind(&run.error)
    .bind(&run.workspace_path)
    .bind(&run.output_path)
    .bind(&run.log_path)
    .bind(&run.created_at)
    .bind(&run.started_at)
    .bind(&run.finished_at)
    .bind(&run.session_id)
    .bind(run.turn_index)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_session_turn(pool: &SqlitePool, run: &Run) -> Result<i64, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let session_id = run
        .session_id
        .as_deref()
        .ok_or_else(|| sqlx::Error::Protocol("session turn requires session_id".into()))?;

    let next: (i64,) =
        sqlx::query_as("SELECT COALESCE(MAX(turn_index), 0) + 1 FROM runs WHERE session_id = ?")
            .bind(session_id)
            .fetch_one(&mut *transaction)
            .await?;
    let turn_index = next.0;

    sqlx::query(
        "INSERT INTO runs (id, prompt, user_prompt, model, priority, scheduled_task_id, status, \
         container_id, exit_code, error, workspace_path, output_path, log_path, created_at, \
         started_at, finished_at, session_id, turn_index) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&run.id)
    .bind(&run.prompt)
    .bind(&run.user_prompt)
    .bind(&run.model)
    .bind(run.priority)
    .bind(&run.scheduled_task_id)
    .bind(run.status)
    .bind(&run.container_id)
    .bind(run.exit_code)
    .bind(&run.error)
    .bind(&run.workspace_path)
    .bind(&run.output_path)
    .bind(&run.log_path)
    .bind(&run.created_at)
    .bind(&run.started_at)
    .bind(&run.finished_at)
    .bind(session_id)
    .bind(turn_index)
    .execute(&mut *transaction)
    .await?;

    sqlx::query("UPDATE sessions SET updated_at = ? WHERE id = ?")
        .bind(&run.created_at)
        .bind(session_id)
        .execute(&mut *transaction)
        .await?;

    if run.status == RunStatus::Queued {
        sqlx::query(
            "INSERT OR IGNORE INTO queue_entries (run_id, session_id, enqueued_at) \
             VALUES (?, ?, ?)",
        )
        .bind(&run.id)
        .bind(session_id)
        .bind(&run.created_at)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(turn_index)
}

pub async fn get_run(pool: &SqlitePool, id: &str) -> Result<Option<Run>, sqlx::Error> {
    sqlx::query_as::<_, Run>(&format!("SELECT {RUN_COLUMNS} FROM runs WHERE id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn list_runs(
    pool: &SqlitePool,
    status: Option<RunStatus>,
    session_id: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<Run>, sqlx::Error> {
    let mut query = format!("SELECT {RUN_COLUMNS} FROM runs WHERE 1 = 1");
    if status.is_some() {
        query.push_str(" AND status = ?");
    }
    if session_id.is_some() {
        query.push_str(" AND session_id = ?");
    }
    query.push_str(" ORDER BY created_at DESC LIMIT ? OFFSET ?");

    let mut request = sqlx::query_as::<_, Run>(&query);
    if let Some(status) = status {
        request = request.bind(status);
    }
    if let Some(session_id) = session_id {
        request = request.bind(session_id);
    }
    request.bind(limit).bind(offset).fetch_all(pool).await
}

pub async fn count_runs(
    pool: &SqlitePool,
    status: Option<RunStatus>,
    session_id: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let mut query = "SELECT COUNT(*) FROM runs WHERE 1 = 1".to_string();
    if status.is_some() {
        query.push_str(" AND status = ?");
    }
    if session_id.is_some() {
        query.push_str(" AND session_id = ?");
    }

    let mut request = sqlx::query_as::<_, (i64,)>(&query);
    if let Some(status) = status {
        request = request.bind(status);
    }
    if let Some(session_id) = session_id {
        request = request.bind(session_id);
    }
    let row = request.fetch_one(pool).await?;
    Ok(row.0)
}

pub async fn list_active_runs(pool: &SqlitePool) -> Result<Vec<Run>, sqlx::Error> {
    sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs WHERE status NOT IN ('succeeded','failed','cancelled') ORDER BY created_at ASC"
    ))
    .fetch_all(pool)
    .await
}

pub async fn list_queue_entries(pool: &SqlitePool) -> Result<Vec<QueueEntryRow>, sqlx::Error> {
    sqlx::query_as::<_, QueueEntryRow>(
        "SELECT q.run_id, q.session_id, q.enqueued_at \
         FROM queue_entries q JOIN runs r ON r.id = q.run_id \
         ORDER BY r.priority ASC, q.enqueued_at ASC, q.id ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_queue_entry(
    pool: &SqlitePool,
    run_id: &str,
) -> Result<Option<QueueEntryRow>, sqlx::Error> {
    sqlx::query_as::<_, QueueEntryRow>(
        "SELECT run_id, session_id, enqueued_at FROM queue_entries WHERE run_id = ?",
    )
    .bind(run_id)
    .fetch_optional(pool)
    .await
}

pub async fn queue_position(pool: &SqlitePool, run_id: &str) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_as::<_, (i64,)>(
        "SELECT position FROM (\
             SELECT run_id, ROW_NUMBER() OVER (ORDER BY enqueued_at ASC, id ASC) AS position \
             FROM queue_entries\
         ) WHERE run_id = ?",
    )
    .bind(run_id)
    .fetch_optional(pool)
    .await
    .map(|row| row.map(|value| value.0))
}

pub async fn count_executing_runs(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM runs \
         WHERE status IN ('preparing', 'starting', 'running', 'cancelling')",
    )
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}

pub async fn count_executing_scheduled(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM runs \
         WHERE scheduled_task_id IS NOT NULL \
           AND status IN ('preparing', 'starting', 'running', 'cancelling')",
    )
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}

pub async fn has_queued_interactive(pool: &SqlitePool) -> Result<bool, sqlx::Error> {
    let row: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM runs WHERE priority = 0 AND status = 'queued'")
            .fetch_one(pool)
            .await?;
    Ok(row.0 > 0)
}

pub async fn list_executing_runs(pool: &SqlitePool) -> Result<Vec<Run>, sqlx::Error> {
    sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs \
         WHERE status IN ('preparing', 'starting', 'running', 'cancelling') \
         ORDER BY COALESCE(started_at, created_at) ASC"
    ))
    .fetch_all(pool)
    .await
}

pub async fn session_has_executing_run(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<bool, sqlx::Error> {
    let row: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM runs WHERE session_id = ? \
         AND status IN ('preparing', 'starting', 'running', 'cancelling')",
    )
    .bind(session_id)
    .fetch_one(pool)
    .await?;
    Ok(row.0 > 0)
}

pub async fn delete_queue_entry(pool: &SqlitePool, run_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn claim_queued_run(pool: &SqlitePool, run_id: &str) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let timestamp = now();
    let result =
        sqlx::query("UPDATE runs SET status = 'preparing' WHERE id = ? AND status = 'queued'")
            .bind(run_id)
            .execute(&mut *transaction)
            .await?;

    if result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }

    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind("queue")
        .bind("Started from queue")
        .bind(&timestamp)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind("status")
        .bind("Preparing workspace")
        .bind(timestamp)
        .execute(&mut *transaction)
        .await?;

    transaction.commit().await?;
    Ok(true)
}

pub async fn cancel_queued_run(pool: &SqlitePool, run_id: &str) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let timestamp = now();
    let result = sqlx::query(
        "UPDATE runs SET status = 'cancelled', finished_at = ? \
         WHERE id = ? AND status = 'queued'",
    )
    .bind(&timestamp)
    .bind(run_id)
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }

    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind("queue")
        .bind("Cancelled while queued")
        .bind(timestamp)
        .execute(&mut *transaction)
        .await?;

    transaction.commit().await?;
    Ok(true)
}

pub async fn repair_queue_entries(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;

    sqlx::query(
        "DELETE FROM queue_entries \
         WHERE NOT EXISTS (SELECT 1 FROM runs WHERE runs.id = queue_entries.run_id \
                           AND runs.status = 'queued')",
    )
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        "INSERT OR IGNORE INTO queue_entries (run_id, session_id, enqueued_at) \
         SELECT id, session_id, created_at FROM runs \
         WHERE status = 'queued' AND session_id IS NOT NULL",
    )
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(())
}

pub async fn ensure_scheduler_state(
    pool: &SqlitePool,
    seed_max_parallelism: usize,
    ceiling: usize,
) -> Result<SchedulerStateRow, sqlx::Error> {
    let seed = (seed_max_parallelism.max(1)).min(ceiling.max(1)) as i64;
    sqlx::query(
        "INSERT INTO scheduler_state (id, paused, max_parallelism, updated_at) \
         VALUES (1, 0, ?, ?) \
         ON CONFLICT(id) DO NOTHING",
    )
    .bind(seed)
    .bind(now())
    .execute(pool)
    .await?;

    let ceiling = ceiling.max(1) as i64;
    sqlx::query(
        "UPDATE scheduler_state SET max_parallelism = ? WHERE id = 1 AND max_parallelism > ?",
    )
    .bind(ceiling)
    .bind(ceiling)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, SchedulerStateRow>(
        "SELECT paused, max_parallelism FROM scheduler_state WHERE id = 1",
    )
    .fetch_one(pool)
    .await
}

pub async fn set_scheduler_paused(
    pool: &SqlitePool,
    paused: bool,
) -> Result<SchedulerStateRow, sqlx::Error> {
    sqlx::query("UPDATE scheduler_state SET paused = ?, updated_at = ? WHERE id = 1")
        .bind(if paused { 1i64 } else { 0i64 })
        .bind(now())
        .execute(pool)
        .await?;
    sqlx::query_as::<_, SchedulerStateRow>(
        "SELECT paused, max_parallelism FROM scheduler_state WHERE id = 1",
    )
    .fetch_one(pool)
    .await
}

pub async fn set_scheduler_max_parallelism(
    pool: &SqlitePool,
    max_parallelism: usize,
) -> Result<SchedulerStateRow, sqlx::Error> {
    sqlx::query("UPDATE scheduler_state SET max_parallelism = ?, updated_at = ? WHERE id = 1")
        .bind(max_parallelism as i64)
        .bind(now())
        .execute(pool)
        .await?;
    sqlx::query_as::<_, SchedulerStateRow>(
        "SELECT paused, max_parallelism FROM scheduler_state WHERE id = 1",
    )
    .fetch_one(pool)
    .await
}

pub async fn list_session_turns(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Vec<Run>, sqlx::Error> {
    sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs WHERE session_id = ? ORDER BY turn_index ASC"
    ))
    .bind(session_id)
    .fetch_all(pool)
    .await
}

pub async fn session_has_active_turns(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<bool, sqlx::Error> {
    let row: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM runs WHERE session_id = ? \
         AND status NOT IN ('succeeded','failed','cancelled')",
    )
    .bind(session_id)
    .fetch_one(pool)
    .await?;
    Ok(row.0 > 0)
}

pub async fn count_session_turns(pool: &SqlitePool, session_id: &str) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM runs WHERE session_id = ?")
        .bind(session_id)
        .fetch_one(pool)
        .await?;
    Ok(row.0)
}

pub async fn previous_turn_output(
    pool: &SqlitePool,
    session_id: &str,
    turn_index: Option<i64>,
) -> Result<Option<String>, sqlx::Error> {
    let Some(turn_index) = turn_index else {
        return Ok(None);
    };
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT output_path FROM runs \
         WHERE session_id = ? AND turn_index < ? AND status = 'succeeded' \
           AND output_path <> '' \
         ORDER BY turn_index DESC LIMIT 1",
    )
    .bind(session_id)
    .bind(turn_index)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| row.0))
}

pub async fn insert_session(pool: &SqlitePool, session: &Session) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO sessions (id, title, workspace_path, state_path, skills, task_id, \
         task_name, task_instructions, origin, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&session.id)
    .bind(&session.title)
    .bind(&session.workspace_path)
    .bind(&session.state_path)
    .bind(&session.skills)
    .bind(&session.task_id)
    .bind(&session.task_name)
    .bind(&session.task_instructions)
    .bind(&session.origin)
    .bind(&session.created_at)
    .bind(&session.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_session(pool: &SqlitePool, id: &str) -> Result<Option<Session>, sqlx::Error> {
    sqlx::query_as::<_, Session>(
        "SELECT id, title, workspace_path, state_path, skills, task_id, task_name, \
         task_instructions, origin, created_at, updated_at \
         FROM sessions WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_sessions(pool: &SqlitePool) -> Result<Vec<SessionListRow>, sqlx::Error> {
    sqlx::query_as::<_, SessionListRow>(
        "SELECT s.id, s.title, s.skills, s.task_id, s.task_name, s.origin, s.created_at, s.updated_at, \
         (SELECT COUNT(*) FROM runs r WHERE r.session_id = s.id) AS turn_count, \
         (SELECT MAX(r.created_at) FROM runs r WHERE r.session_id = s.id) AS last_activity, \
         EXISTS(SELECT 1 FROM runs r WHERE r.session_id = s.id \
                AND r.status NOT IN ('succeeded','failed','cancelled')) AS has_active_turn, \
         (SELECT r.id FROM runs r WHERE r.session_id = s.id \
                ORDER BY r.turn_index DESC LIMIT 1) AS latest_turn_id, \
         (SELECT r.status FROM runs r WHERE r.session_id = s.id \
                ORDER BY r.turn_index DESC LIMIT 1) AS latest_turn_status \
         FROM sessions s \
         WHERE s.origin = 'user' \
         ORDER BY COALESCE(last_activity, s.created_at) DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_session_list_row(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<SessionListRow>, sqlx::Error> {
    sqlx::query_as::<_, SessionListRow>(
        "SELECT s.id, s.title, s.skills, s.task_id, s.task_name, s.origin, s.created_at, s.updated_at, \
         (SELECT COUNT(*) FROM runs r WHERE r.session_id = s.id) AS turn_count, \
         (SELECT MAX(r.created_at) FROM runs r WHERE r.session_id = s.id) AS last_activity, \
         EXISTS(SELECT 1 FROM runs r WHERE r.session_id = s.id \
                AND r.status NOT IN ('succeeded','failed','cancelled')) AS has_active_turn, \
         (SELECT r.id FROM runs r WHERE r.session_id = s.id \
                ORDER BY r.turn_index DESC LIMIT 1) AS latest_turn_id, \
         (SELECT r.status FROM runs r WHERE r.session_id = s.id \
                ORDER BY r.turn_index DESC LIMIT 1) AS latest_turn_status \
         FROM sessions s WHERE s.id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_scheduled_tasks(pool: &SqlitePool) -> Result<Vec<ScheduledTaskRow>, sqlx::Error> {
    sqlx::query_as::<_, ScheduledTaskRow>(
        "SELECT s.id, s.name, s.prompt, s.skills, s.schedule_kind, s.interval_minutes, \
         s.at_time, s.enabled, s.telegram_mode, s.telegram_focus, s.session_id, \
         s.next_run_at, s.last_run_at, s.last_error, s.created_at, s.updated_at, \
         (SELECT r.status FROM runs r WHERE r.scheduled_task_id = s.id \
          ORDER BY r.created_at DESC LIMIT 1) AS last_status \
         FROM scheduled_tasks s ORDER BY s.created_at DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_scheduled_task(
    pool: &SqlitePool,
    id: &str,
) -> Result<Option<ScheduledTaskRow>, sqlx::Error> {
    sqlx::query_as::<_, ScheduledTaskRow>(
        "SELECT s.id, s.name, s.prompt, s.skills, s.schedule_kind, s.interval_minutes, \
         s.at_time, s.enabled, s.telegram_mode, s.telegram_focus, s.session_id, \
         s.next_run_at, s.last_run_at, s.last_error, s.created_at, s.updated_at, \
         (SELECT r.status FROM runs r WHERE r.scheduled_task_id = s.id \
          ORDER BY r.created_at DESC LIMIT 1) AS last_status \
         FROM scheduled_tasks s WHERE s.id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list_due_scheduled_tasks(
    pool: &SqlitePool,
    now: &str,
) -> Result<Vec<ScheduledTaskRow>, sqlx::Error> {
    sqlx::query_as::<_, ScheduledTaskRow>(
        "SELECT s.id, s.name, s.prompt, s.skills, s.schedule_kind, s.interval_minutes, \
         s.at_time, s.enabled, s.telegram_mode, s.telegram_focus, s.session_id, \
         s.next_run_at, s.last_run_at, s.last_error, s.created_at, s.updated_at, \
         (SELECT r.status FROM runs r WHERE r.scheduled_task_id = s.id \
          ORDER BY r.created_at DESC LIMIT 1) AS last_status \
         FROM scheduled_tasks s \
         WHERE s.enabled = 1 AND s.next_run_at IS NOT NULL AND s.next_run_at <= ? \
         ORDER BY s.next_run_at ASC",
    )
    .bind(now)
    .fetch_all(pool)
    .await
}

pub async fn insert_scheduled_task(
    pool: &SqlitePool,
    task: &ScheduledTaskRow,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO scheduled_tasks (id, name, prompt, skills, schedule_kind, \
         interval_minutes, at_time, enabled, telegram_mode, telegram_focus, session_id, \
         next_run_at, last_run_at, last_error, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&task.id)
    .bind(&task.name)
    .bind(&task.prompt)
    .bind(&task.skills)
    .bind(&task.schedule_kind)
    .bind(task.interval_minutes)
    .bind(&task.at_time)
    .bind(task.enabled)
    .bind(&task.telegram_mode)
    .bind(&task.telegram_focus)
    .bind(&task.session_id)
    .bind(&task.next_run_at)
    .bind(&task.last_run_at)
    .bind(&task.last_error)
    .bind(&task.created_at)
    .bind(&task.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_scheduled_task(
    pool: &SqlitePool,
    task: &ScheduledTaskRow,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE scheduled_tasks SET name = ?, prompt = ?, skills = ?, schedule_kind = ?, \
         interval_minutes = ?, at_time = ?, enabled = ?, telegram_mode = ?, \
         telegram_focus = ?, session_id = ?, next_run_at = ?, last_run_at = ?, \
         last_error = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&task.name)
    .bind(&task.prompt)
    .bind(&task.skills)
    .bind(&task.schedule_kind)
    .bind(task.interval_minutes)
    .bind(&task.at_time)
    .bind(task.enabled)
    .bind(&task.telegram_mode)
    .bind(&task.telegram_focus)
    .bind(&task.session_id)
    .bind(&task.next_run_at)
    .bind(&task.last_run_at)
    .bind(&task.last_error)
    .bind(&task.updated_at)
    .bind(&task.id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_scheduled_task(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM scheduled_tasks WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn update_session_origin_skills_title(
    pool: &SqlitePool,
    id: &str,
    origin: &str,
    skills: &str,
    title: &str,
    updated_at: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sessions SET origin = ?, skills = ?, title = ?, updated_at = ? WHERE id = ?",
    )
    .bind(origin)
    .bind(skills)
    .bind(title)
    .bind(updated_at)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_telegram_settings(
    pool: &SqlitePool,
) -> Result<Option<TelegramSettingsRow>, sqlx::Error> {
    sqlx::query_as::<_, TelegramSettingsRow>(
        "SELECT bot_token_ciphertext, bot_token_nonce, bot_token_hint, chat_id, updated_at \
         FROM telegram_settings WHERE id = 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn upsert_telegram_settings(
    pool: &SqlitePool,
    ciphertext: &[u8],
    nonce: &[u8],
    hint: &str,
    chat_id: &str,
) -> Result<TelegramSettingsRow, sqlx::Error> {
    let updated_at = now();
    sqlx::query(
        "INSERT INTO telegram_settings \
         (id, bot_token_ciphertext, bot_token_nonce, bot_token_hint, chat_id, updated_at) \
         VALUES (1, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET bot_token_ciphertext = excluded.bot_token_ciphertext, \
         bot_token_nonce = excluded.bot_token_nonce, bot_token_hint = excluded.bot_token_hint, \
         chat_id = excluded.chat_id, updated_at = excluded.updated_at",
    )
    .bind(ciphertext)
    .bind(nonce)
    .bind(hint)
    .bind(chat_id)
    .bind(&updated_at)
    .execute(pool)
    .await?;
    Ok(TelegramSettingsRow {
        bot_token_ciphertext: ciphertext.to_vec(),
        bot_token_nonce: nonce.to_vec(),
        bot_token_hint: hint.to_string(),
        chat_id: chat_id.to_string(),
        updated_at,
    })
}

pub async fn list_tasks(pool: &SqlitePool) -> Result<Vec<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        "SELECT id, name, description, instructions, skills, created_at, updated_at \
         FROM tasks ORDER BY updated_at DESC, name ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn get_task(pool: &SqlitePool, id: &str) -> Result<Option<Task>, sqlx::Error> {
    sqlx::query_as::<_, Task>(
        "SELECT id, name, description, instructions, skills, created_at, updated_at \
         FROM tasks WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn insert_task(pool: &SqlitePool, task: &Task) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO tasks (id, name, description, instructions, skills, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&task.id)
    .bind(&task.name)
    .bind(&task.description)
    .bind(&task.instructions)
    .bind(&task.skills)
    .bind(&task.created_at)
    .bind(&task.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_task(pool: &SqlitePool, task: &Task) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE tasks SET name = ?, description = ?, instructions = ?, skills = ?, \
         updated_at = ? WHERE id = ?",
    )
    .bind(&task.name)
    .bind(&task.description)
    .bind(&task.instructions)
    .bind(&task.skills)
    .bind(&task.updated_at)
    .bind(&task.id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete_task(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn update_session_title_if_empty(
    pool: &SqlitePool,
    id: &str,
    title: &str,
    updated_at: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sessions SET title = ?, updated_at = ? \
         WHERE id = ? AND trim(title) = ''",
    )
    .bind(title)
    .bind(updated_at)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_session(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM queue_entries WHERE session_id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM runs WHERE session_id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    let result = sqlx::query("DELETE FROM sessions WHERE id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub async fn append_event(
    pool: &SqlitePool,
    run_id: &str,
    kind: &str,
    message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind(kind)
        .bind(message)
        .bind(now())
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_events(pool: &SqlitePool, run_id: &str) -> Result<Vec<RunEvent>, sqlx::Error> {
    sqlx::query_as::<_, RunEvent>(
        "SELECT id, kind, message, created_at FROM run_events WHERE run_id = ? ORDER BY id ASC",
    )
    .bind(run_id)
    .fetch_all(pool)
    .await
}

pub async fn transition(
    pool: &SqlitePool,
    run_id: &str,
    from: RunStatus,
    to: RunStatus,
    message: &str,
) -> Result<bool, sqlx::Error> {
    if !from.can_transition_to(to) {
        return Ok(false);
    }
    let timestamp = now();
    let result = sqlx::query(
        "UPDATE runs SET status = ?1, \
         started_at = CASE WHEN ?1 = 'running' AND started_at IS NULL THEN ?2 ELSE started_at END, \
         finished_at = CASE WHEN ?1 IN ('succeeded','failed','cancelled') THEN ?2 ELSE finished_at END \
         WHERE id = ?3 AND status = ?4",
    )
    .bind(to.as_str())
    .bind(&timestamp)
    .bind(run_id)
    .bind(from.as_str())
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Ok(false);
    }

    let event_message = if message.is_empty() {
        format!("{} → {}", from, to)
    } else {
        message.to_string()
    };
    append_event(pool, run_id, "status", &event_message).await?;
    Ok(true)
}

pub async fn finish_run(
    pool: &SqlitePool,
    run_id: &str,
    status: RunStatus,
    exit_code: Option<i64>,
    error: Option<&str>,
    message: &str,
) -> Result<bool, sqlx::Error> {
    let timestamp = now();
    let mut transaction = pool.begin().await?;
    let result = sqlx::query(
        "UPDATE runs SET status = ?, finished_at = ?, exit_code = ?, error = ? \
         WHERE id = ? AND status NOT IN ('succeeded','failed','cancelled')",
    )
    .bind(status)
    .bind(&timestamp)
    .bind(exit_code)
    .bind(error)
    .bind(run_id)
    .execute(&mut *transaction)
    .await?;

    if result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }
    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind("status")
        .bind(message)
        .bind(timestamp)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(true)
}

pub async fn set_container_id(
    pool: &SqlitePool,
    run_id: &str,
    container_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE runs SET container_id = ? WHERE id = ?")
        .bind(container_id)
        .bind(run_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_run(pool: &SqlitePool, run_id: &str) -> Result<bool, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    let result = sqlx::query("DELETE FROM runs WHERE id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(result.rows_affected() > 0)
}

pub async fn list_artifacts(pool: &SqlitePool, run_id: &str) -> Result<Vec<Artifact>, sqlx::Error> {
    sqlx::query_as::<_, Artifact>(
        "SELECT relative_path, size_bytes, sha256, skipped FROM run_artifacts \
         WHERE run_id = ? ORDER BY relative_path ASC",
    )
    .bind(run_id)
    .fetch_all(pool)
    .await
}

pub async fn replace_artifacts(
    pool: &SqlitePool,
    run_id: &str,
    artifacts: &[Artifact],
) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM run_artifacts WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    for artifact in artifacts {
        sqlx::query(
            "INSERT INTO run_artifacts (run_id, relative_path, size_bytes, sha256, skipped) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(run_id)
        .bind(&artifact.relative_path)
        .bind(artifact.size_bytes)
        .bind(&artifact.sha256)
        .bind(artifact.skipped)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn list_skill_secrets(
    pool: &SqlitePool,
    skill_name: &str,
) -> Result<Vec<SkillSecretRow>, sqlx::Error> {
    sqlx::query_as::<_, SkillSecretRow>(
        "SELECT env_name, ciphertext, nonce, hint, enabled \
         FROM skill_secrets WHERE skill_name = ? ORDER BY env_name",
    )
    .bind(skill_name)
    .fetch_all(pool)
    .await
}

pub async fn get_skill_secret(
    pool: &SqlitePool,
    skill_name: &str,
    env_name: &str,
) -> Result<Option<SkillSecretRow>, sqlx::Error> {
    sqlx::query_as::<_, SkillSecretRow>(
        "SELECT env_name, ciphertext, nonce, hint, enabled \
         FROM skill_secrets WHERE skill_name = ? AND env_name = ?",
    )
    .bind(skill_name)
    .bind(env_name)
    .fetch_optional(pool)
    .await
}

pub async fn set_skill_secrets_enabled(
    pool: &SqlitePool,
    skill_name: &str,
    enabled: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE skill_secrets SET enabled = ?, updated_at = ? WHERE skill_name = ?")
        .bind(if enabled { 1i64 } else { 0i64 })
        .bind(now())
        .bind(skill_name)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn delete_skill_secret(
    pool: &SqlitePool,
    skill_name: &str,
    env_name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM skill_secrets WHERE skill_name = ? AND env_name = ?")
        .bind(skill_name)
        .bind(env_name)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn upsert_skill_secret(
    pool: &SqlitePool,
    skill_name: &str,
    env_name: &str,
    ciphertext: &[u8],
    nonce: &[u8],
    hint: &str,
) -> Result<SkillSecretRow, sqlx::Error> {
    let updated_at = now();
    sqlx::query(
        "INSERT INTO skill_secrets \
         (skill_name, env_name, ciphertext, nonce, hint, enabled, updated_at) \
         VALUES (?, ?, ?, ?, ?, 1, ?) \
         ON CONFLICT(skill_name, env_name) DO UPDATE SET \
         ciphertext = excluded.ciphertext, nonce = excluded.nonce, \
         hint = excluded.hint, enabled = 1, updated_at = excluded.updated_at",
    )
    .bind(skill_name)
    .bind(env_name)
    .bind(ciphertext)
    .bind(nonce)
    .bind(hint)
    .bind(&updated_at)
    .execute(pool)
    .await?;

    Ok(SkillSecretRow {
        env_name: env_name.to_string(),
        ciphertext: ciphertext.to_vec(),
        nonce: nonce.to_vec(),
        hint: hint.to_string(),
        enabled: 1,
    })
}

pub async fn get_provider_settings(
    pool: &SqlitePool,
) -> Result<Option<ProviderSettingsRow>, sqlx::Error> {
    sqlx::query_as::<_, ProviderSettingsRow>(
        "SELECT base_url, model, api_key_ciphertext, api_key_nonce, api_key_hint, updated_at \
         FROM provider_settings WHERE id = 1",
    )
    .fetch_optional(pool)
    .await
}

pub async fn upsert_provider_settings(
    pool: &SqlitePool,
    base_url: &str,
    model: &str,
    ciphertext: &[u8],
    nonce: &[u8],
    hint: &str,
) -> Result<ProviderSettingsRow, sqlx::Error> {
    let updated_at = now();
    sqlx::query(
        "INSERT INTO provider_settings \
         (id, base_url, model, api_key_ciphertext, api_key_nonce, api_key_hint, updated_at) \
         VALUES (1, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(id) DO UPDATE SET base_url = excluded.base_url, model = excluded.model, \
         api_key_ciphertext = excluded.api_key_ciphertext, api_key_nonce = excluded.api_key_nonce, \
         api_key_hint = excluded.api_key_hint, updated_at = excluded.updated_at",
    )
    .bind(base_url)
    .bind(model)
    .bind(ciphertext)
    .bind(nonce)
    .bind(hint)
    .bind(&updated_at)
    .execute(pool)
    .await?;

    Ok(ProviderSettingsRow {
        base_url: base_url.to_string(),
        model: model.to_string(),
        api_key_ciphertext: ciphertext.to_vec(),
        api_key_nonce: nonce.to_vec(),
        api_key_hint: hint.to_string(),
        updated_at,
    })
}

pub async fn migrate_legacy_data(pool: &SqlitePool, config: &Config) -> anyhow::Result<()> {
    migrate_standalone_runs(pool, config).await?;
    cancel_extra_active_turns(pool).await?;
    repair_queue_entries(pool).await?;
    ensure_scheduler_state(
        pool,
        config.max_concurrent_runs,
        config.max_parallelism_ceiling,
    )
    .await?;
    Ok(())
}

async fn migrate_standalone_runs(pool: &SqlitePool, config: &Config) -> anyhow::Result<()> {
    let standalone = sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs WHERE session_id IS NULL ORDER BY created_at ASC"
    ))
    .fetch_all(pool)
    .await?;

    for run in standalone {
        let session_id = Uuid::new_v4().to_string();
        let workspace = config.session_workspace(&session_id);
        let state_path = config.session_state_path(&session_id);
        let turn_output = config.session_turn_output(&session_id, &run.id);
        let turn_log = config.session_turn_log(&session_id, &run.id);

        if let Some(parent) = workspace.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir_all(config.session_logs_dir(&session_id))?;

        move_path(Path::new(&run.output_path), &turn_output)?;
        move_path(Path::new(&run.log_path), &turn_log)?;
        move_path(Path::new(&run.workspace_path), &workspace)?;

        let session = Session {
            id: session_id.clone(),
            title: crate::title::summarize_prompt(&run.prompt),
            workspace_path: workspace.to_string_lossy().to_string(),
            state_path: state_path.to_string_lossy().to_string(),
            skills: "[]".to_string(),
            task_id: None,
            task_name: String::new(),
            task_instructions: String::new(),
            origin: "user".to_string(),
            created_at: run.created_at.clone(),
            updated_at: now(),
        };
        insert_session(pool, &session).await?;

        sqlx::query(
            "UPDATE runs SET session_id = ?, turn_index = 1, workspace_path = ?, \
             output_path = ?, log_path = ? WHERE id = ?",
        )
        .bind(&session_id)
        .bind(workspace.to_string_lossy().to_string())
        .bind(turn_output.to_string_lossy().to_string())
        .bind(turn_log.to_string_lossy().to_string())
        .bind(&run.id)
        .execute(pool)
        .await?;

        append_event(
            pool,
            &run.id,
            "migration",
            "Migrated standalone run into a one-turn session",
        )
        .await?;

        if let Some(parent) = Path::new(&run.workspace_path).parent() {
            let _ = fs::remove_dir(parent);
        }
    }

    Ok(())
}

async fn cancel_extra_active_turns(pool: &SqlitePool) -> anyhow::Result<()> {
    let active = sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs \
         WHERE session_id IS NOT NULL \
           AND status NOT IN ('succeeded', 'failed', 'cancelled') \
         ORDER BY session_id ASC, turn_index ASC"
    ))
    .fetch_all(pool)
    .await?;

    let mut by_session: HashMap<String, Vec<Run>> = HashMap::new();
    for run in active {
        if let Some(session_id) = run.session_id.clone() {
            by_session.entry(session_id).or_default().push(run);
        }
    }

    for runs in by_session.values() {
        if runs.len() < 2 {
            continue;
        }
        let keeper = runs
            .iter()
            .find(|run| run.status != RunStatus::Queued)
            .unwrap_or(&runs[0]);
        for run in runs {
            if run.id != keeper.id {
                cancel_extra_turn(pool, &run.id).await?;
            }
        }
    }

    Ok(())
}

async fn cancel_extra_turn(pool: &SqlitePool, run_id: &str) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let timestamp = now();
    let result = sqlx::query(
        "UPDATE runs SET status = 'cancelled', finished_at = ? \
         WHERE id = ? AND status NOT IN ('succeeded', 'failed', 'cancelled')",
    )
    .bind(&timestamp)
    .bind(run_id)
    .execute(&mut *transaction)
    .await?;
    if result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(());
    }
    sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
        .bind(run_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("INSERT INTO run_events (run_id, kind, message, created_at) VALUES (?, ?, ?, ?)")
        .bind(run_id)
        .bind("migration")
        .bind("Cancelled by queue migration: sessions may have only one active or queued turn")
        .bind(timestamp)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if from == to || !from.exists() {
        return Ok(());
    }
    if to.exists() {
        if from.is_dir() && to.is_dir() {
            merge_dir(from, to)?;
            fs::remove_dir_all(from)?;
        }
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_path(from, to)?;
            if from.is_dir() {
                fs::remove_dir_all(from)
            } else {
                fs::remove_file(from)
            }
        }
    }
}

fn merge_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() && target.is_dir() {
            merge_dir(&entry.path(), &target)?;
        } else if !target.exists() {
            copy_path(&entry.path(), &target)?;
        }
    }
    Ok(())
}

fn copy_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_path(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_pool;

    fn sample_run(id: &str) -> Run {
        Run {
            id: id.to_string(),
            prompt: "hello".into(),
            user_prompt: None,
            model: "test-model".into(),
            priority: 0,
            scheduled_task_id: None,
            status: RunStatus::Queued,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: format!("/tmp/{id}/workspace"),
            output_path: format!("/tmp/{id}/workspace/output"),
            log_path: format!("/tmp/{id}/logs.txt"),
            created_at: now(),
            started_at: None,
            finished_at: None,
            session_id: None,
            turn_index: None,
        }
    }

    #[tokio::test]
    async fn inserts_lists_and_transitions_runs() {
        let pool = test_pool().await;
        let run = sample_run("run-1");
        insert_run(&pool, &run).await.unwrap();

        assert_eq!(
            get_run(&pool, "run-1").await.unwrap().unwrap().status,
            RunStatus::Queued
        );
        assert!(transition(
            &pool,
            "run-1",
            RunStatus::Queued,
            RunStatus::Preparing,
            "prepare"
        )
        .await
        .unwrap());
        assert!(transition(
            &pool,
            "run-1",
            RunStatus::Preparing,
            RunStatus::Starting,
            "start"
        )
        .await
        .unwrap());
        assert!(transition(
            &pool,
            "run-1",
            RunStatus::Starting,
            RunStatus::Running,
            "running"
        )
        .await
        .unwrap());

        let running = get_run(&pool, "run-1").await.unwrap().unwrap();
        assert!(running.started_at.is_some());

        assert!(
            finish_run(&pool, "run-1", RunStatus::Succeeded, Some(0), None, "done")
                .await
                .unwrap()
        );
        let finished = get_run(&pool, "run-1").await.unwrap().unwrap();
        assert_eq!(finished.status, RunStatus::Succeeded);
        assert!(finished.finished_at.is_some());
        assert_eq!(list_events(&pool, "run-1").await.unwrap().len(), 4);
    }

    #[tokio::test]
    async fn stores_and_reads_provider_settings() {
        let pool = test_pool().await;
        assert!(get_provider_settings(&pool).await.unwrap().is_none());
        let row =
            upsert_provider_settings(&pool, "https://example.test/v1", "m", b"ct", b"n", "sk-…")
                .await
                .unwrap();
        assert_eq!(row.base_url, "https://example.test/v1");
        let stored = get_provider_settings(&pool).await.unwrap().unwrap();
        assert_eq!(stored.model, "m");
        assert_eq!(stored.api_key_hint, "sk-…");
    }

    #[tokio::test]
    async fn replaces_artifacts() {
        let pool = test_pool().await;
        insert_run(&pool, &sample_run("run-2")).await.unwrap();
        let artifacts = vec![Artifact {
            relative_path: "response.md".into(),
            size_bytes: 3,
            sha256: "abc".into(),
            skipped: false,
        }];
        replace_artifacts(&pool, "run-2", &artifacts).await.unwrap();
        assert_eq!(list_artifacts(&pool, "run-2").await.unwrap().len(), 1);
        replace_artifacts(&pool, "run-2", &[]).await.unwrap();
        assert!(list_artifacts(&pool, "run-2").await.unwrap().is_empty());
    }

    fn sample_session(id: &str) -> crate::models::Session {
        crate::models::Session {
            id: id.to_string(),
            title: String::new(),
            workspace_path: format!("/tmp/{id}/workspace"),
            state_path: format!("/tmp/{id}/state.json"),
            skills: "[]".to_string(),
            task_id: None,
            task_name: String::new(),
            task_instructions: String::new(),
            origin: "user".to_string(),
            created_at: now(),
            updated_at: now(),
        }
    }

    fn sample_session_turn(id: &str, session_id: &str) -> Run {
        let mut run = sample_run(id);
        run.session_id = Some(session_id.to_string());
        run
    }

    #[tokio::test]
    async fn lists_sessions_and_orders_turns() {
        let pool = test_pool().await;
        let session = sample_session("session-1");
        insert_session(&pool, &session).await.unwrap();

        let first = sample_session_turn("turn-1", "session-1");
        let second = sample_session_turn("turn-2", "session-1");
        assert_eq!(insert_session_turn(&pool, &first).await.unwrap(), 1);
        assert_eq!(queue_position(&pool, "turn-1").await.unwrap(), Some(1));
        finish_run(&pool, "turn-1", RunStatus::Succeeded, Some(0), None, "ok")
            .await
            .unwrap();
        assert_eq!(insert_session_turn(&pool, &second).await.unwrap(), 2);
        assert_eq!(queue_position(&pool, "turn-2").await.unwrap(), Some(1));

        let sessions = list_sessions(&pool).await.unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].turn_count, 2);
        assert_eq!(sessions[0].latest_turn_id.as_deref(), Some("turn-2"));
        assert!(sessions[0].has_active_turn);

        let turns = list_session_turns(&pool, "session-1").await.unwrap();
        assert_eq!(
            turns.iter().map(|run| run.id.as_str()).collect::<Vec<_>>(),
            vec!["turn-1", "turn-2"]
        );
        assert!(session_has_active_turns(&pool, "session-1").await.unwrap());

        finish_run(&pool, "turn-2", RunStatus::Succeeded, Some(0), None, "ok")
            .await
            .unwrap();
        assert!(!session_has_active_turns(&pool, "session-1").await.unwrap());

        assert!(delete_session(&pool, "session-1").await.unwrap());
        assert!(get_session(&pool, "session-1").await.unwrap().is_none());
        assert!(get_run(&pool, "turn-1").await.unwrap().is_none());
        assert!(get_run(&pool, "turn-2").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn queue_entries_are_fifo_and_positions_close_up() {
        let pool = test_pool().await;
        insert_session(&pool, &sample_session("session-a"))
            .await
            .unwrap();
        insert_session(&pool, &sample_session("session-b"))
            .await
            .unwrap();

        let first = sample_session_turn("turn-a", "session-a");
        let second = sample_session_turn("turn-b", "session-b");
        insert_session_turn(&pool, &first).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        insert_session_turn(&pool, &second).await.unwrap();

        let entries = list_queue_entries(&pool).await.unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.run_id.as_str())
                .collect::<Vec<_>>(),
            vec!["turn-a", "turn-b"]
        );
        assert_eq!(queue_position(&pool, "turn-a").await.unwrap(), Some(1));
        assert_eq!(queue_position(&pool, "turn-b").await.unwrap(), Some(2));

        assert!(claim_queued_run(&pool, "turn-a").await.unwrap());
        assert!(get_queue_entry(&pool, "turn-a").await.unwrap().is_none());
        assert_eq!(queue_position(&pool, "turn-b").await.unwrap(), Some(1));
    }

    #[tokio::test]
    async fn repair_queue_entries_removes_terminal_and_backfills_missing() {
        let pool = test_pool().await;
        insert_session(&pool, &sample_session("session-repair"))
            .await
            .unwrap();
        let run = sample_session_turn("turn-repair", "session-repair");
        insert_session_turn(&pool, &run).await.unwrap();

        sqlx::query("DELETE FROM queue_entries WHERE run_id = ?")
            .bind(&run.id)
            .execute(&pool)
            .await
            .unwrap();
        repair_queue_entries(&pool).await.unwrap();
        assert!(get_queue_entry(&pool, &run.id).await.unwrap().is_some());

        sqlx::query("UPDATE runs SET status = 'succeeded' WHERE id = ?")
            .bind(&run.id)
            .execute(&pool)
            .await
            .unwrap();
        repair_queue_entries(&pool).await.unwrap();
        assert!(get_queue_entry(&pool, &run.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn scheduler_state_persists_pause_and_parallelism() {
        let pool = test_pool().await;
        let state = ensure_scheduler_state(&pool, 2, 16).await.unwrap();
        assert_eq!(state.max_parallelism, 2);
        assert_eq!(state.paused, 0);

        set_scheduler_paused(&pool, true).await.unwrap();
        set_scheduler_max_parallelism(&pool, 5).await.unwrap();
        let state = ensure_scheduler_state(&pool, 2, 16).await.unwrap();
        assert_eq!(state.paused, 1);
        assert_eq!(state.max_parallelism, 5);

        let clamped = ensure_scheduler_state(&pool, 2, 3).await.unwrap();
        assert_eq!(clamped.max_parallelism, 3);
    }

    #[tokio::test]
    async fn migration_cancels_extra_active_turns_in_a_session() {
        let temp = tempfile::TempDir::new().unwrap();
        let mut config = Config::from_env().unwrap();
        config.data_dir = temp.path().to_path_buf();
        config.max_concurrent_runs = 2;
        config.max_parallelism_ceiling = 16;

        let pool = test_pool().await;
        insert_session(&pool, &sample_session("session-extra"))
            .await
            .unwrap();
        // Simulate legacy data that predates the one-active-turn trigger.
        sqlx::query("DROP TRIGGER enforce_one_active_turn")
            .execute(&pool)
            .await
            .unwrap();
        let first = sample_session_turn("turn-first", "session-extra");
        let second = sample_session_turn("turn-second", "session-extra");
        insert_session_turn(&pool, &first).await.unwrap();
        insert_session_turn(&pool, &second).await.unwrap();

        migrate_legacy_data(&pool, &config).await.unwrap();

        assert_eq!(
            get_run(&pool, "turn-first").await.unwrap().unwrap().status,
            RunStatus::Queued
        );
        assert_eq!(
            get_run(&pool, "turn-second").await.unwrap().unwrap().status,
            RunStatus::Cancelled
        );
        assert!(get_queue_entry(&pool, "turn-first")
            .await
            .unwrap()
            .is_some());
        assert!(get_queue_entry(&pool, "turn-second")
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn migrates_a_standalone_run_into_a_session_turn() {
        let temp = tempfile::TempDir::new().unwrap();
        let mut config = Config::from_env().unwrap();
        config.data_dir = temp.path().to_path_buf();
        config.max_concurrent_runs = 2;
        config.max_parallelism_ceiling = 16;

        let pool = test_pool().await;
        let mut run = sample_run("legacy-run");
        run.workspace_path = temp
            .path()
            .join("runs/legacy-run/workspace")
            .to_string_lossy()
            .to_string();
        run.output_path = format!("{}/output", run.workspace_path);
        run.log_path = temp
            .path()
            .join("runs/legacy-run/logs.txt")
            .to_string_lossy()
            .to_string();
        std::fs::create_dir_all(&run.output_path).unwrap();
        std::fs::write(format!("{}/index.html", run.output_path), "<h1>legacy</h1>").unwrap();
        std::fs::write(&run.log_path, "legacy log").unwrap();
        insert_run(&pool, &run).await.unwrap();

        migrate_legacy_data(&pool, &config).await.unwrap();

        let migrated = get_run(&pool, "legacy-run").await.unwrap().unwrap();
        let session_id = migrated.session_id.expect("session id");
        assert_eq!(migrated.turn_index, Some(1));
        assert!(get_session(&pool, &session_id).await.unwrap().is_some());
        assert!(get_queue_entry(&pool, "legacy-run")
            .await
            .unwrap()
            .is_some());
        assert!(std::path::Path::new(&migrated.output_path)
            .join("index.html")
            .exists());
        assert!(std::path::Path::new(&migrated.log_path).exists());
        assert!(list_events(&pool, "legacy-run")
            .await
            .unwrap()
            .iter()
            .any(|event| event.kind == "migration"));
    }
}
