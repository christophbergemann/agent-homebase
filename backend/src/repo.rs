use chrono::{SecondsFormat, Utc};
use sqlx::SqlitePool;

use crate::models::{Artifact, ProviderSettingsRow, Run, RunEvent, RunStatus};

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

const RUN_COLUMNS: &str = "id, prompt, model, status, container_id, exit_code, error, \
     workspace_path, output_path, log_path, created_at, started_at, finished_at";

pub async fn insert_run(pool: &SqlitePool, run: &Run) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO runs (id, prompt, model, status, container_id, exit_code, error, \
         workspace_path, output_path, log_path, created_at, started_at, finished_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&run.id)
    .bind(&run.prompt)
    .bind(&run.model)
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
    .execute(pool)
    .await?;
    Ok(())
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
    limit: i64,
    offset: i64,
) -> Result<Vec<Run>, sqlx::Error> {
    if let Some(status) = status {
        sqlx::query_as::<_, Run>(&format!(
            "SELECT {RUN_COLUMNS} FROM runs WHERE status = ? ORDER BY created_at DESC LIMIT ? OFFSET ?"
        ))
        .bind(status)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as::<_, Run>(&format!(
            "SELECT {RUN_COLUMNS} FROM runs ORDER BY created_at DESC LIMIT ? OFFSET ?"
        ))
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    }
}

pub async fn count_runs(pool: &SqlitePool, status: Option<RunStatus>) -> Result<i64, sqlx::Error> {
    let row: (i64,) = if let Some(status) = status {
        sqlx::query_as("SELECT COUNT(*) FROM runs WHERE status = ?")
            .bind(status)
            .fetch_one(pool)
            .await?
    } else {
        sqlx::query_as("SELECT COUNT(*) FROM runs")
            .fetch_one(pool)
            .await?
    };
    Ok(row.0)
}

pub async fn list_active_runs(pool: &SqlitePool) -> Result<Vec<Run>, sqlx::Error> {
    sqlx::query_as::<_, Run>(&format!(
        "SELECT {RUN_COLUMNS} FROM runs WHERE status NOT IN ('succeeded','failed','cancelled') ORDER BY created_at ASC"
    ))
    .fetch_all(pool)
    .await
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
    let result = sqlx::query(
        "UPDATE runs SET status = ?, finished_at = ?, exit_code = ?, error = ? \
         WHERE id = ? AND status NOT IN ('succeeded','failed','cancelled')",
    )
    .bind(status)
    .bind(&timestamp)
    .bind(exit_code)
    .bind(error)
    .bind(run_id)
    .execute(pool)
    .await?;

    if result.rows_affected() == 0 {
        return Ok(false);
    }
    append_event(pool, run_id, "status", message).await?;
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
    let result = sqlx::query("DELETE FROM runs WHERE id = ?")
        .bind(run_id)
        .execute(pool)
        .await?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_pool;

    fn sample_run(id: &str) -> Run {
        Run {
            id: id.to_string(),
            prompt: "hello".into(),
            model: "test-model".into(),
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
}
