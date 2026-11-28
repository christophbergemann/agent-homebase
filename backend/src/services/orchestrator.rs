use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::SqlitePool;
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, Mutex, OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::{Run, RunStatus};
use crate::repo;
use crate::services::capture::{capture, CaptureOutcome};
use crate::services::docker::{ContainerSpec, DockerEngine, LogChunk, MANAGED_LABEL, RUN_ID_LABEL};
use crate::services::provider::{ProviderService, ResolvedProvider};

pub struct Orchestrator {
    config: Arc<Config>,
    pool: SqlitePool,
    docker: Arc<dyn DockerEngine>,
    provider: Arc<ProviderService>,
    semaphore: Arc<Semaphore>,
    cancel_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl Orchestrator {
    pub fn new(
        config: Arc<Config>,
        pool: SqlitePool,
        docker: Arc<dyn DockerEngine>,
        provider: Arc<ProviderService>,
    ) -> Arc<Self> {
        let semaphore = Arc::new(Semaphore::new(config.max_concurrent_runs));
        Arc::new(Self {
            config,
            pool,
            docker,
            provider,
            semaphore,
            cancel_tokens: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub async fn enqueue(self: &Arc<Self>, run_id: &str) {
        let token = CancellationToken::new();
        self.cancel_tokens
            .lock()
            .await
            .insert(run_id.to_string(), token.clone());

        let this = Arc::clone(self);
        let id = run_id.to_string();

        tokio::spawn(async move {
            let permit = this.semaphore.clone().acquire_owned().await;
            if let Ok(permit) = permit {
                if let Err(error) = this.run_attempt(&id, token.clone(), permit).await {
                    this.fail(&id, &format!("{error:#}")).await;
                }
            }
            this.cancel_tokens.lock().await.remove(&id);
        });
    }

    pub async fn cancel(&self, run_id: &str) -> AppResult<Run> {
        let run = self
            .load_run(run_id)
            .await
            .map_err(|error| AppError::internal(error.to_string()))?;

        if !run.status.is_active() {
            return Err(AppError::conflict("the run has already finished"));
        }

        if run.status == RunStatus::Queued {
            let _ = repo::transition(
                &self.pool,
                run_id,
                RunStatus::Queued,
                RunStatus::Cancelled,
                "Cancelled before start",
            )
            .await?;
            if let Some(token) = self.cancel_tokens.lock().await.get(run_id) {
                token.cancel();
            }
            return self
                .load_run(run_id)
                .await
                .map_err(|error| AppError::internal(error.to_string()));
        }

        if run.status == RunStatus::Cancelling {
            if let Some(token) = self.cancel_tokens.lock().await.get(run_id) {
                token.cancel();
            }
            return Ok(run);
        }

        let has_task = self.cancel_tokens.lock().await.contains_key(run_id);
        if has_task {
            let _ = repo::transition(
                &self.pool,
                run_id,
                run.status,
                RunStatus::Cancelling,
                "Cancellation requested",
            )
            .await?;
            if let Some(token) = self.cancel_tokens.lock().await.get(run_id) {
                token.cancel();
            }
        } else {
            // No live task (backend restarted); force the container down ourselves.
            if let Some(container_id) = &run.container_id {
                let _ = self.docker.stop(container_id, 10).await;
                let _ = self.docker.kill(container_id).await;
                let _ = self.docker.remove(container_id).await;
            }
            let _ = repo::finish_run(
                &self.pool,
                run_id,
                RunStatus::Cancelled,
                run.exit_code,
                None,
                "Cancelled",
            )
            .await?;
        }

        self.load_run(run_id)
            .await
            .map_err(|error| AppError::internal(error.to_string()))
    }

    pub async fn reconcile(self: &Arc<Self>) -> Result<()> {
        let active = repo::list_active_runs(&self.pool).await?;
        let managed = match self.docker.list_managed().await {
            Ok(managed) => managed,
            Err(error) => {
                tracing::warn!(%error, "could not list managed containers during reconciliation");
                Vec::new()
            }
        };
        let managed_by_run: HashMap<String, _> = managed
            .iter()
            .map(|container| (container.run_id.clone(), container.clone()))
            .collect();

        for run in active {
            if run.status == RunStatus::Queued {
                if let Some(container) = managed_by_run.get(&run.id) {
                    let _ = self.docker.remove(&container.id).await;
                }
                self.enqueue(&run.id).await;
                continue;
            }

            let container = run
                .container_id
                .as_ref()
                .and_then(|id| managed.iter().find(|container| &container.id == id));

            match container {
                Some(container) if container.running => {
                    self.adopt(run, container.id.clone()).await?;
                }
                _ => {
                    self.finish_interrupted(&run).await?;
                }
            }
        }

        // Remove containers that belong to missing or finished runs.
        for container in managed {
            match repo::get_run(&self.pool, &container.run_id).await? {
                Some(run) if !run.status.is_terminal() => {}
                _ => {
                    let _ = self.docker.remove(&container.id).await;
                }
            }
        }

        Ok(())
    }

    async fn adopt(self: &Arc<Self>, run: Run, container_id: String) -> Result<()> {
        match self.docker.is_running(&container_id).await {
            Ok(Some(true)) => {}
            _ => {
                self.finish_interrupted(&run).await?;
                return Ok(());
            }
        }

        let cancelled = run.status == RunStatus::Cancelling;
        if !cancelled && run.status != RunStatus::Running {
            let _ = repo::transition(
                &self.pool,
                &run.id,
                run.status,
                RunStatus::Running,
                "Adopted running container after restart",
            )
            .await?;
        }

        let token = CancellationToken::new();
        if cancelled {
            token.cancel();
        }
        self.cancel_tokens
            .lock()
            .await
            .insert(run.id.clone(), token.clone());

        let this = Arc::clone(self);
        let id = run.id.clone();
        tokio::spawn(async move {
            if let Err(error) = this.monitor(&id, &container_id, &token).await {
                this.fail(&id, &format!("{error:#}")).await;
            }
            this.cleanup_container(&container_id).await;
            this.cancel_tokens.lock().await.remove(&id);
        });

        Ok(())
    }

    async fn run_attempt(
        self: &Arc<Self>,
        run_id: &str,
        token: CancellationToken,
        _permit: OwnedSemaphorePermit,
    ) -> Result<()> {
        let run = self.load_run(run_id).await?;

        if run.status != RunStatus::Queued {
            if run.status == RunStatus::Cancelling {
                self.finish_cancelled(&run).await?;
            }
            return Ok(());
        }
        if token.is_cancelled() {
            self.finish_cancelled(&run).await?;
            return Ok(());
        }

        if !repo::transition(
            &self.pool,
            run_id,
            RunStatus::Queued,
            RunStatus::Preparing,
            "Preparing workspace",
        )
        .await?
        {
            return Ok(());
        }

        self.prepare_workspace(&run)?;

        let provider = self
            .provider
            .resolved()
            .await
            .map_err(|error| anyhow::anyhow!(error.to_string()))?;

        match self.docker.image_exists(&self.config.runtime_image).await {
            Ok(true) => {}
            Ok(false) => {
                self.fail(
                    run_id,
                    &format!(
                        "runtime image '{}' is missing; build it with scripts/build-image.ps1",
                        self.config.runtime_image
                    ),
                )
                .await;
                return Ok(());
            }
            Err(error) => {
                self.fail(run_id, &format!("Docker is unavailable: {error:#}"))
                    .await;
                return Ok(());
            }
        }

        if token.is_cancelled() {
            self.finish_cancelled_by_id(run_id).await?;
            return Ok(());
        }

        if !repo::transition(
            &self.pool,
            run_id,
            RunStatus::Preparing,
            RunStatus::Starting,
            "Starting container",
        )
        .await?
        {
            return Ok(());
        }

        let spec = self.container_spec(&run, &provider);
        let container_id = match self.docker.create_and_start(&spec).await {
            Ok(container_id) => container_id,
            Err(error) => {
                self.fail(run_id, &format!("could not start container: {error:#}"))
                    .await;
                return Ok(());
            }
        };

        repo::set_container_id(&self.pool, run_id, &container_id).await?;
        repo::append_event(
            &self.pool,
            run_id,
            "status",
            &format!("Container {} started", short_id(&container_id)),
        )
        .await?;

        if !repo::transition(
            &self.pool,
            run_id,
            RunStatus::Starting,
            RunStatus::Running,
            "Container running",
        )
        .await?
        {
            let _ = self.docker.stop(&container_id, 10).await;
            let _ = self.docker.kill(&container_id).await;
            self.finish_cancelled_by_id(run_id).await?;
            self.cleanup_container(&container_id).await;
            return Ok(());
        }

        if token.is_cancelled() {
            let _ = self.docker.stop(&container_id, 10).await;
            let _ = self.docker.kill(&container_id).await;
            self.finish_cancelled_by_id(run_id).await?;
            self.cleanup_container(&container_id).await;
            return Ok(());
        }

        let result = self.monitor(run_id, &container_id, &token).await;
        self.cleanup_container(&container_id).await;
        result
    }

    async fn monitor(
        self: &Arc<Self>,
        run_id: &str,
        container_id: &str,
        token: &CancellationToken,
    ) -> Result<()> {
        let run = self.load_run(run_id).await?;
        let (tx, rx) = mpsc::channel::<LogChunk>(64);
        let writer = tokio::spawn(write_logs(
            PathBuf::from(&run.log_path),
            rx,
            self.config.log_limit_bytes,
        ));
        let docker = self.docker.clone();
        let container_for_logs = container_id.to_string();
        let follower = tokio::spawn(async move {
            if let Err(error) = docker.follow_logs(&container_for_logs, tx).await {
                tracing::warn!(%error, "container log stream ended with an error");
            }
        });

        let mut timed_out = false;
        let wait_result = {
            let sleep = tokio::time::sleep(self.config.run_timeout);
            tokio::pin!(sleep);
            tokio::select! {
                result = self.docker.wait(container_id) => Some(result),
                _ = token.cancelled() => None,
                _ = &mut sleep => {
                    timed_out = true;
                    None
                }
            }
        };

        let cancelled = token.is_cancelled();
        if cancelled || timed_out {
            let _ = self.docker.stop(container_id, 10).await;
            let _ = self.docker.kill(container_id).await;
        }

        let _ = tokio::time::timeout(Duration::from_secs(5), follower).await;
        let _ = tokio::time::timeout(Duration::from_secs(5), writer).await;

        let mut status = RunStatus::Failed;
        let mut exit_code = None;
        let mut error_message = None;

        if cancelled {
            status = RunStatus::Cancelled;
        } else if timed_out {
            error_message = Some(format!(
                "run exceeded the {} second wall-clock limit{}",
                self.config.run_timeout.as_secs(),
                tail_suffix(&run.log_path)
            ));
        } else {
            match wait_result {
                Some(Ok(code)) => {
                    exit_code = Some(code);
                    if code == 0 {
                        status = RunStatus::Succeeded;
                    } else {
                        error_message = Some(format!(
                            "container exited with code {code}{}",
                            tail_suffix(&run.log_path)
                        ));
                    }
                }
                Some(Err(error)) => {
                    error_message = Some(format!("failed waiting for container: {error:#}"));
                }
                None => {
                    error_message = Some("container wait ended unexpectedly".to_string());
                }
            }
        }

        let captured = capture(&self.config, &run);
        match captured {
            Ok(outcome) => {
                repo::replace_artifacts(&self.pool, run_id, &outcome.artifacts).await?;
                let count = outcome
                    .artifacts
                    .iter()
                    .filter(|artifact| !artifact.skipped)
                    .count();
                repo::append_event(
                    &self.pool,
                    run_id,
                    "artifact",
                    &format!("Captured {count} artifact(s)"),
                )
                .await?;
                if status == RunStatus::Succeeded {
                    status = reconcile_harness_status(&outcome, &mut error_message);
                }
            }
            Err(error) => {
                status = RunStatus::Failed;
                error_message = Some(format!("capturing output failed: {error:#}"));
            }
        }

        let message = match status {
            RunStatus::Succeeded => "Run succeeded",
            RunStatus::Cancelled => "Run cancelled",
            RunStatus::Failed => "Run failed",
            _ => "Run finished",
        };
        let _ = repo::finish_run(
            &self.pool,
            run_id,
            status,
            exit_code,
            error_message.as_deref(),
            message,
        )
        .await?;

        Ok(())
    }

    fn prepare_workspace(&self, run: &Run) -> Result<()> {
        let workspace = PathBuf::from(&run.workspace_path);
        let homebase_dir = workspace.join(".homebase");
        let output = PathBuf::from(&run.output_path);
        fs::create_dir_all(&homebase_dir)
            .with_context(|| format!("creating {}", homebase_dir.display()))?;
        fs::create_dir_all(&output).with_context(|| format!("creating {}", output.display()))?;
        if let Some(parent) = PathBuf::from(&run.log_path).parent() {
            fs::create_dir_all(parent)?;
        }
        let input = serde_json::json!({
            "runId": run.id,
            "prompt": run.prompt,
            "model": run.model,
        });
        fs::write(
            homebase_dir.join("input.json"),
            serde_json::to_vec_pretty(&input)?,
        )
        .with_context(|| format!("writing input for run {}", run.id))?;
        fs::write(&run.log_path, b"").context("resetting run log")?;
        Ok(())
    }

    fn container_spec(&self, run: &Run, provider: &ResolvedProvider) -> ContainerSpec {
        let attempt_timeout = self
            .config
            .run_timeout
            .as_millis()
            .saturating_sub(30_000)
            .max(10_000);

        let env = vec![
            ("HOMEBASE_RUN_ID".into(), run.id.clone()),
            (
                "HOMEBASE_INPUT_PATH".into(),
                "/workspace/.homebase/input.json".into(),
            ),
            ("OPENAI_BASE_URL".into(), provider.base_url.clone()),
            ("OPENAI_API_KEY".into(), provider.api_key.clone()),
            ("AGENT_PROVIDER_ID".into(), "openai-compatible".into()),
            ("AGENT_MODEL".into(), run.model.clone()),
            ("AGENT_MODEL_VISION".into(), "false".into()),
            ("AGENT_PREWARM".into(), "false".into()),
            ("AGENT_PREWARM_BROWSER".into(), "false".into()),
            ("AGENT_SKILL_DIRS".into(), String::new()),
            ("AGENT_DEFINITION_DIRS".into(), String::new()),
            (
                "AGENT_CONFIG_PATH".into(),
                "/nonexistent/agent.config.json".into(),
            ),
            ("AGENT_WORKSPACE".into(), "/workspace".into()),
            ("AGENT_MAX_STEPS".into(), "80".into()),
            ("AGENT_MAX_OUTPUT_TOKENS".into(), "16000".into()),
            (
                "AGENT_ATTEMPT_TIMEOUT_MS".into(),
                attempt_timeout.to_string(),
            ),
            ("HOME".into(), "/tmp".into()),
            ("NODE_ENV".into(), "production".into()),
        ];

        let mut labels = HashMap::new();
        labels.insert(MANAGED_LABEL.to_string(), "true".to_string());
        labels.insert(RUN_ID_LABEL.to_string(), run.id.clone());

        ContainerSpec {
            name: format!("homebase-{}", short_id(&run.id)),
            image: self.config.runtime_image.clone(),
            workspace: run.workspace_path.clone(),
            env,
            labels,
            memory_bytes: self.config.container_memory_bytes,
            nano_cpus: self.config.container_nano_cpus,
            pids_limit: self.config.container_pids_limit,
        }
    }

    async fn cleanup_container(&self, container_id: &str) {
        if self.config.keep_containers {
            return;
        }
        let _ = self.docker.remove(container_id).await;
    }

    async fn fail(&self, run_id: &str, message: &str) {
        let Ok(Some(run)) = repo::get_run(&self.pool, run_id).await else {
            return;
        };
        if run.status.is_terminal() {
            return;
        }
        if let Some(container_id) = &run.container_id {
            let _ = self.docker.stop(container_id, 10).await;
            let _ = self.docker.kill(container_id).await;
            let _ = self.docker.remove(container_id).await;
        }
        let _ = repo::finish_run(
            &self.pool,
            run_id,
            RunStatus::Failed,
            run.exit_code,
            Some(message),
            &format!("Failed: {message}"),
        )
        .await;
    }

    async fn finish_cancelled(&self, run: &Run) -> Result<()> {
        let _ = repo::finish_run(
            &self.pool,
            &run.id,
            RunStatus::Cancelled,
            run.exit_code,
            None,
            "Cancelled before start",
        )
        .await?;
        Ok(())
    }

    async fn finish_cancelled_by_id(&self, run_id: &str) -> Result<()> {
        let run = self.load_run(run_id).await?;
        self.finish_cancelled(&run).await
    }

    async fn finish_interrupted(&self, run: &Run) -> Result<()> {
        let (status, message) = if run.status == RunStatus::Cancelling {
            (
                RunStatus::Cancelled,
                "Cancelled while the backend was restarting",
            )
        } else {
            (
                RunStatus::Failed,
                "interrupted by backend restart (no live container found)",
            )
        };
        let _ = repo::finish_run(
            &self.pool,
            &run.id,
            status,
            run.exit_code,
            if status == RunStatus::Failed {
                Some(message)
            } else {
                None
            },
            message,
        )
        .await?;
        Ok(())
    }

    async fn load_run(&self, run_id: &str) -> Result<Run> {
        repo::get_run(&self.pool, run_id)
            .await?
            .with_context(|| format!("run {run_id} not found"))
    }
}

fn reconcile_harness_status(
    outcome: &CaptureOutcome,
    error_message: &mut Option<String>,
) -> RunStatus {
    match outcome.result_status.as_deref() {
        Some("cancelled") => RunStatus::Cancelled,
        Some("failed") => {
            if error_message.is_none() {
                *error_message = Some(
                    outcome
                        .result_error
                        .clone()
                        .unwrap_or_else(|| "the runtime harness reported failure".to_string()),
                );
            }
            RunStatus::Failed
        }
        _ => {
            if !outcome.response_exists {
                *error_message = Some("output/response.md was not produced by the run".to_string());
                RunStatus::Failed
            } else {
                RunStatus::Succeeded
            }
        }
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(12).collect()
}

fn tail_suffix(log_path: &str) -> String {
    let tail = read_tail(log_path, 1_200);
    if tail.trim().is_empty() {
        String::new()
    } else {
        format!("; last logs: {tail}")
    }
}

fn read_tail(path: &str, max_chars: usize) -> String {
    let Ok(bytes) = fs::read(path) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(max_chars);
    chars[start..].iter().collect::<String>().trim().to_string()
}

async fn write_logs(path: PathBuf, mut rx: mpsc::Receiver<LogChunk>, limit: u64) {
    let Ok(mut file) = tokio::fs::File::create(&path).await else {
        return;
    };
    let mut written: u64 = 0;
    let mut truncated = false;

    while let Some(chunk) = rx.recv().await {
        if written >= limit {
            truncated = true;
            continue;
        }
        let remaining = limit - written;
        let take = chunk.bytes.len().min(remaining as usize);
        if take > 0 {
            if file.write_all(&chunk.bytes[..take]).await.is_err() {
                return;
            }
            written += take as u64;
        }
        if take < chunk.bytes.len() {
            truncated = true;
        }
    }

    if truncated {
        let _ = file
            .write_all(b"\n[log truncated at the configured limit]\n")
            .await;
    }
    let _ = file.flush().await;
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;
    use crate::db::test_pool;
    use crate::models::{ProviderUpdateInput, RunStatus};
    use crate::secret::SecretBox;
    use crate::services::fake_docker::FakeDocker;

    struct Harness {
        orchestrator: Arc<Orchestrator>,
        docker: Arc<FakeDocker>,
        pool: sqlx::SqlitePool,
        config: Config,
        _temp: TempDir,
    }

    async fn harness(wait_delay: Duration, exit_code: i64, with_image: bool) -> Harness {
        let temp = TempDir::new().expect("temp dir");
        let mut config = Config::from_env().expect("config");
        config.data_dir = temp.path().to_path_buf();
        config.static_dir = temp.path().join("dist");
        config.max_concurrent_runs = 2;
        config.run_timeout = Duration::from_secs(5);
        config.runtime_image = "test-image:0.1.0".to_string();
        config.keep_containers = false;

        let pool = test_pool().await;
        let docker = Arc::new(FakeDocker::new());
        docker.set_wait_delay(wait_delay);
        docker.set_exit_code(exit_code);
        docker.set_write_response(true);
        if with_image {
            docker.add_image(&config.runtime_image);
        }

        let provider = Arc::new(ProviderService::new(
            pool.clone(),
            Arc::new(SecretBox::from_key([5u8; 32])),
        ));
        provider
            .upsert(ProviderUpdateInput {
                base_url: "https://provider.test/v1".into(),
                model: "test-model".into(),
                api_key: Some("test-key".into()),
            })
            .await
            .expect("provider settings");

        let orchestrator = Orchestrator::new(
            Arc::new(config.clone()),
            pool.clone(),
            docker.clone(),
            provider,
        );

        Harness {
            orchestrator,
            docker,
            pool,
            config,
            _temp: temp,
        }
    }

    fn make_run(config: &Config, id: &str) -> Run {
        Run {
            id: id.to_string(),
            prompt: "test prompt".into(),
            model: "test-model".into(),
            status: RunStatus::Queued,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: config.workspace_dir(id).to_string_lossy().to_string(),
            output_path: config.output_dir(id).to_string_lossy().to_string(),
            log_path: config.log_path(id).to_string_lossy().to_string(),
            created_at: repo::now(),
            started_at: None,
            finished_at: None,
        }
    }

    async fn wait_for_status(pool: &sqlx::SqlitePool, id: &str, wanted: RunStatus) -> Run {
        for _ in 0..200 {
            let run = repo::get_run(pool, id).await.unwrap().unwrap();
            if run.status == wanted {
                return run;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("run {id} did not reach {wanted}");
    }

    async fn wait_for_terminal(pool: &sqlx::SqlitePool, id: &str) -> Run {
        for _ in 0..400 {
            let run = repo::get_run(pool, id).await.unwrap().unwrap();
            if run.status.is_terminal() {
                return run;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("run {id} did not finish");
    }

    #[tokio::test]
    async fn runs_a_container_to_success_and_captures_output() {
        let harness = harness(Duration::ZERO, 0, true).await;
        let run = make_run(&harness.config, "run-success");
        repo::insert_run(&harness.pool, &run).await.unwrap();
        repo::append_event(&harness.pool, &run.id, "status", "queued")
            .await
            .unwrap();

        harness.orchestrator.enqueue(&run.id).await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        let artifacts = repo::list_artifacts(&harness.pool, &run.id).await.unwrap();
        assert!(artifacts
            .iter()
            .any(|artifact| artifact.relative_path == "response.md"));
        assert!(std::fs::read_to_string(&run.log_path)
            .unwrap()
            .contains("fake container log"));

        let (spec_count, label_matches) = {
            let specs = harness.docker.specs.lock().unwrap();
            (
                specs.len(),
                specs.first().and_then(|spec| spec.labels.get(RUN_ID_LABEL)) == Some(&run.id),
            )
        };
        assert_eq!(spec_count, 1);
        assert!(label_matches);

        for _ in 0..20 {
            let removed = {
                let removed = harness.docker.removed.lock().unwrap();
                !removed.is_empty()
            };
            if removed {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(!harness.docker.removed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn fails_before_start_when_the_image_is_missing() {
        let harness = harness(Duration::ZERO, 0, false).await;
        let run = make_run(&harness.config, "run-missing-image");
        repo::insert_run(&harness.pool, &run).await.unwrap();

        harness.orchestrator.enqueue(&run.id).await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("missing"));
        assert!(harness.docker.specs.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn cancels_a_running_container() {
        let harness = harness(Duration::from_secs(30), 0, true).await;
        let run = make_run(&harness.config, "run-cancel");
        repo::insert_run(&harness.pool, &run).await.unwrap();

        harness.orchestrator.enqueue(&run.id).await;
        wait_for_status(&harness.pool, &run.id, RunStatus::Running).await;
        harness.orchestrator.cancel(&run.id).await.unwrap();

        let finished = wait_for_terminal(&harness.pool, &run.id).await;
        assert_eq!(finished.status, RunStatus::Cancelled);
    }

    #[tokio::test]
    async fn fails_a_timed_out_run() {
        let mut harness = harness(Duration::from_secs(30), 0, true).await;
        harness.config.run_timeout = Duration::from_millis(150);
        // Rebuild the orchestrator with the shorter timeout.
        harness.orchestrator = Orchestrator::new(
            Arc::new(harness.config.clone()),
            harness.pool.clone(),
            harness.docker.clone(),
            Arc::new(ProviderService::new(
                harness.pool.clone(),
                Arc::new(SecretBox::from_key([5u8; 32])),
            )),
        );
        let run = make_run(&harness.config, "run-timeout");
        repo::insert_run(&harness.pool, &run).await.unwrap();

        harness.orchestrator.enqueue(&run.id).await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("wall-clock"));
    }

    #[tokio::test]
    async fn reconcile_fails_an_orphaned_active_run() {
        let harness = harness(Duration::ZERO, 0, true).await;
        let mut run = make_run(&harness.config, "run-orphan");
        run.status = RunStatus::Running;
        run.container_id = Some("gone-container".into());
        repo::insert_run(&harness.pool, &run).await.unwrap();

        harness.orchestrator.reconcile().await.unwrap();

        let finished = repo::get_run(&harness.pool, &run.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("interrupted"));
    }
}
