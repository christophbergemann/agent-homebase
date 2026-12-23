use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::SqlitePool;
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, Mutex, Notify};
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::{
    QueueEntryDto, QueueStatusDto, Run, RunStatus, RunSummaryDto, SchedulerStateRow,
};
use crate::repo;
use crate::services::capture::{capture, CaptureOutcome};
use crate::services::docker::{ContainerSpec, DockerEngine, LogChunk, MANAGED_LABEL, RUN_ID_LABEL};
use crate::services::provider::{ProviderService, ResolvedProvider};
use crate::services::session_state;
use crate::services::skills::SkillService;
use crate::services::telegram::TelegramService;

pub struct Orchestrator {
    config: Arc<Config>,
    pool: SqlitePool,
    docker: Arc<dyn DockerEngine>,
    provider: Arc<ProviderService>,
    skills: Arc<SkillService>,
    telegram: Arc<TelegramService>,
    cancel_tokens: Arc<Mutex<HashMap<String, CancellationToken>>>,
    reserved_slots: Arc<AtomicUsize>,
    notify: Arc<Notify>,
}

impl Orchestrator {
    pub fn new(
        config: Arc<Config>,
        pool: SqlitePool,
        docker: Arc<dyn DockerEngine>,
        provider: Arc<ProviderService>,
        skills: Arc<SkillService>,
        telegram: Arc<TelegramService>,
    ) -> Arc<Self> {
        let orchestrator = Arc::new(Self {
            config,
            pool,
            docker,
            provider,
            skills,
            telegram,
            cancel_tokens: Arc::new(Mutex::new(HashMap::new())),
            reserved_slots: Arc::new(AtomicUsize::new(0)),
            notify: Arc::new(Notify::new()),
        });
        spawn_scheduler(orchestrator.clone());
        orchestrator
    }

    pub async fn enqueue(&self, _run_id: &str) {
        self.notify.notify_one();
    }

    pub async fn queue_status(&self) -> AppResult<QueueStatusDto> {
        let state = self.scheduler_state().await?;
        let entries = repo::list_queue_entries(&self.pool).await?;
        let mut queued = Vec::new();
        for entry in &entries {
            let Some(run) = repo::get_run(&self.pool, &entry.run_id).await? else {
                continue;
            };
            if run.status != RunStatus::Queued {
                continue;
            }
            let position = (queued.len() + 1) as i64;
            queued.push(QueueEntryDto {
                position,
                run: RunSummaryDto::from_run_with_queue(&run, position, entry.enqueued_at.clone()),
                session_id: entry.session_id.clone(),
                enqueued_at: entry.enqueued_at.clone(),
            });
        }

        let running = repo::list_executing_runs(&self.pool).await?;
        let running_count = running.len() as i64;
        let max_parallelism = self.effective_max(&state);
        let reserved = self.reserved_slots.load(Ordering::SeqCst) as i64;
        let slots_available = (max_parallelism - running_count - reserved).max(0);

        Ok(QueueStatusDto {
            paused: state.paused != 0,
            max_parallelism,
            running_count,
            slots_available,
            queued,
            running: running.iter().map(RunSummaryDto::from).collect(),
        })
    }

    pub async fn set_paused(&self, paused: bool) -> AppResult<QueueStatusDto> {
        self.scheduler_state().await?;
        repo::set_scheduler_paused(&self.pool, paused).await?;
        self.record_queue_state_event(paused).await?;
        self.notify.notify_one();
        self.queue_status().await
    }

    async fn record_queue_state_event(&self, paused: bool) -> AppResult<()> {
        let entries = repo::list_queue_entries(&self.pool).await?;
        for entry in entries {
            let Some(run) = repo::get_run(&self.pool, &entry.run_id).await? else {
                continue;
            };
            if run.status != RunStatus::Queued {
                continue;
            }
            let message = if paused {
                "Queue paused; this turn will not start until the queue resumes"
            } else {
                "Queue resumed; this turn is eligible to start"
            };
            repo::append_event(&self.pool, &entry.run_id, "queue", message).await?;
        }
        Ok(())
    }

    pub async fn set_max_parallelism(&self, max_parallelism: usize) -> AppResult<QueueStatusDto> {
        let ceiling = self.config.max_parallelism_ceiling.max(1);
        if max_parallelism < 1 || max_parallelism > ceiling {
            return Err(AppError::bad_request(format!(
                "maxParallelism must be between 1 and {ceiling}"
            )));
        }
        self.scheduler_state().await?;
        repo::set_scheduler_max_parallelism(&self.pool, max_parallelism).await?;
        self.notify.notify_one();
        self.queue_status().await
    }

    async fn scheduler_state(&self) -> AppResult<SchedulerStateRow> {
        Ok(repo::ensure_scheduler_state(
            &self.pool,
            self.config.max_concurrent_runs,
            self.config.max_parallelism_ceiling,
        )
        .await?)
    }

    fn effective_max(&self, state: &SchedulerStateRow) -> i64 {
        state
            .max_parallelism
            .max(1)
            .min(self.config.max_parallelism_ceiling.max(1) as i64)
    }

    async fn schedule_once(self: &Arc<Self>) -> Result<()> {
        let state = self.scheduler_state().await?;
        if state.paused != 0 {
            return Ok(());
        }

        let max = self.effective_max(&state) as usize;
        let executing = repo::count_executing_runs(&self.pool).await? as usize;
        let reserved = self.reserved_slots.load(Ordering::SeqCst);
        let used = executing.saturating_add(reserved);
        let available = max.saturating_sub(used);
        if available == 0 {
            return Ok(());
        }

        let entries = repo::list_queue_entries(&self.pool).await?;
        let mut scheduled_active = repo::count_executing_scheduled(&self.pool).await? as usize;
        let interactive_queued = repo::has_queued_interactive(&self.pool).await?;
        let mut selected = 0usize;
        for entry in entries {
            if selected >= available {
                break;
            }

            let Some(run) = repo::get_run(&self.pool, &entry.run_id).await? else {
                repo::delete_queue_entry(&self.pool, &entry.run_id).await?;
                continue;
            };
            if run.status != RunStatus::Queued {
                repo::delete_queue_entry(&self.pool, &entry.run_id).await?;
                continue;
            }
            if run.priority > 0 && (scheduled_active >= 1 || interactive_queued) {
                continue;
            }
            if repo::session_has_executing_run(&self.pool, &entry.session_id).await? {
                continue;
            }

            self.reserved_slots.fetch_add(1, Ordering::SeqCst);
            let guard = SlotGuard::new(self.reserved_slots.clone());
            let token = CancellationToken::new();
            self.cancel_tokens
                .lock()
                .await
                .insert(run.id.clone(), token.clone());

            let this = Arc::clone(self);
            let run_id = run.id.clone();
            tokio::spawn(async move {
                if let Err(error) = this.execute_claimed(&run_id, token, guard).await {
                    this.fail(&run_id, &format!("{error:#}")).await;
                }
                this.cancel_tokens.lock().await.remove(&run_id);
                this.notify.notify_one();
            });
            if run.priority > 0 {
                scheduled_active += 1;
            }
            selected += 1;
        }

        Ok(())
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
            if repo::cancel_queued_run(&self.pool, run_id).await? {
                if let Some(token) = self.cancel_tokens.lock().await.get(run_id) {
                    token.cancel();
                }
                self.notify.notify_one();
                return self
                    .load_run(run_id)
                    .await
                    .map_err(|error| AppError::internal(error.to_string()));
            }
            // A scheduler task may have claimed the run between the read and the
            // update. Re-read and continue through the active cancellation path.
            let refreshed = self
                .load_run(run_id)
                .await
                .map_err(|error| AppError::internal(error.to_string()))?;
            if refreshed.status.is_terminal() {
                return Ok(refreshed);
            }
            return self.cancel_active(refreshed).await;
        }

        self.cancel_active(run).await
    }

    async fn cancel_active(&self, run: Run) -> AppResult<Run> {
        let run_id = &run.id;
        if !run.status.is_active() {
            return Ok(run);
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
        self.reserved_slots.store(0, Ordering::SeqCst);
        repo::repair_queue_entries(&self.pool).await?;
        let active = repo::list_active_runs(&self.pool).await?;
        let managed = match self.docker.list_managed().await {
            Ok(managed) => managed,
            Err(error) => {
                tracing::warn!(%error, "could not list managed containers during reconciliation");
                Vec::new()
            }
        };

        for run in active {
            if run.status == RunStatus::Queued {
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
                Some(run) if !run.status.is_terminal() && run.status != RunStatus::Queued => {}
                _ => {
                    let _ = self.docker.remove(&container.id).await;
                }
            }
        }

        self.notify.notify_one();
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
            this.notify.notify_one();
        });

        Ok(())
    }

    async fn execute_claimed(
        self: &Arc<Self>,
        run_id: &str,
        token: CancellationToken,
        mut guard: SlotGuard,
    ) -> Result<()> {
        let claimed = repo::claim_queued_run(&self.pool, run_id).await?;
        guard.release();
        if !claimed {
            return Ok(());
        }
        if token.is_cancelled() {
            self.finish_cancelled_by_id(run_id).await?;
            return Ok(());
        }
        self.run_claimed(run_id, token).await
    }

    async fn run_claimed(self: &Arc<Self>, run_id: &str, token: CancellationToken) -> Result<()> {
        let run = self.load_run(run_id).await?;

        if run.status != RunStatus::Preparing {
            if run.status == RunStatus::Cancelling {
                self.finish_cancelled(&run).await?;
            }
            return Ok(());
        }
        if token.is_cancelled() {
            self.finish_cancelled(&run).await?;
            return Ok(());
        }

        let session_id = run
            .session_id
            .as_deref()
            .context("run is missing a session reference")?;
        let session = repo::get_session(&self.pool, session_id)
            .await?
            .with_context(|| format!("session {session_id} not found"))?;
        let selected_skills = self.skills.selected_from_json(&session.skills);
        let mut skill_env = self
            .skills
            .stage_and_resolve(session_id, &selected_skills)
            .await?;
        if let Some(schedule_id) = run.scheduled_task_id.as_deref() {
            match repo::get_scheduled_task(&self.pool, schedule_id).await? {
                Some(schedule) if schedule.telegram_mode == "important" => {
                    match self.telegram.resolved().await {
                        Ok(telegram) => {
                            skill_env.push(("TELEGRAM_BOT_TOKEN".to_string(), telegram.bot_token));
                            skill_env.push(("TELEGRAM_CHAT_ID".to_string(), telegram.chat_id));
                        }
                        Err(error) => {
                            repo::append_event(
                                &self.pool,
                                &run.id,
                                "status",
                                &format!(
                                    "Telegram is not configured; important updates will not be sent ({error})"
                                ),
                            )
                            .await?;
                        }
                    }
                }
                _ => {}
            }
        }

        self.prepare_workspace(&run).await?;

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

        let spec = self.container_spec(&run, &provider, &skill_env, !selected_skills.is_empty());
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
        let mut completed_by_result = false;
        let result_path = PathBuf::from(&run.output_path).join("result.json");
        let mut result_poll = tokio::time::interval(Duration::from_secs(2));
        result_poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        result_poll.tick().await;
        let wait = self.docker.wait(container_id);
        tokio::pin!(wait);
        let wait_result = {
            let sleep = tokio::time::sleep(self.config.run_timeout);
            tokio::pin!(sleep);
            loop {
                tokio::select! {
                    result = &mut wait => break Some(result),
                    _ = token.cancelled() => break None,
                    _ = &mut sleep => {
                        timed_out = true;
                        break None;
                    }
                    _ = result_poll.tick() => {
                        if result_path.is_file() {
                            // The harness writes result.json atomically as its last step. A
                            // lingering process (open sockets, timers, or a slow shutdown)
                            // should not keep the run active until the wall-clock limit.
                            completed_by_result = true;
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            break None;
                        }
                    }
                }
            }
        };

        let cancelled = token.is_cancelled();
        if cancelled || timed_out || completed_by_result {
            let _ = self.docker.stop(container_id, 10).await;
            let _ = self.docker.kill(container_id).await;
        }
        if completed_by_result {
            repo::append_event(
                &self.pool,
                run_id,
                "status",
                "Harness result detected; stopping the lingering container",
            )
            .await?;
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
                if completed_by_result || status == RunStatus::Succeeded {
                    status = reconcile_harness_status(&outcome, &mut error_message);
                    if completed_by_result && status == RunStatus::Succeeded {
                        error_message = None;
                    }
                }
            }
            Err(error) => {
                status = RunStatus::Failed;
                error_message = Some(format!("capturing output failed: {error:#}"));
            }
        }

        if status == RunStatus::Succeeded {
            if let Some(session_id) = &run.session_id {
                match session_state::promote_state(&self.config, session_id, run_id) {
                    Ok(()) => {
                        repo::append_event(&self.pool, run_id, "state", "Session state updated")
                            .await?;
                    }
                    Err(error) => {
                        status = RunStatus::Failed;
                        error_message =
                            Some(format!("session state could not be persisted: {error:#}"));
                    }
                }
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

        self.notify_scheduled_run(&run, status, error_message.as_deref())
            .await;

        Ok(())
    }

    async fn notify_scheduled_run(&self, run: &Run, status: RunStatus, error: Option<&str>) {
        let Some(schedule_id) = run.scheduled_task_id.as_deref() else {
            return;
        };
        let Ok(Some(schedule)) = repo::get_scheduled_task(&self.pool, schedule_id).await else {
            return;
        };
        if schedule.telegram_mode != "always" {
            return;
        }
        let text = match status {
            RunStatus::Succeeded => {
                let response =
                    fs::read_to_string(PathBuf::from(&run.output_path).join("response.md"))
                        .ok()
                        .filter(|value| !value.trim().is_empty())
                        .unwrap_or_else(|| "The run finished successfully.".to_string());
                format!(
                    "Scheduled task \"{}\" succeeded.\n\n{}",
                    schedule.name,
                    response.trim()
                )
            }
            RunStatus::Cancelled => {
                format!("Scheduled task \"{}\" was cancelled.", schedule.name)
            }
            RunStatus::Failed => format!(
                "Scheduled task \"{}\" failed: {}",
                schedule.name,
                error.unwrap_or("unknown error")
            ),
            _ => return,
        };
        match self.telegram.send_text(&text).await {
            Ok(()) => {
                let _ = repo::append_event(
                    &self.pool,
                    &run.id,
                    "telegram",
                    "Telegram notification sent",
                )
                .await;
            }
            Err(error) => {
                let _ = repo::append_event(
                    &self.pool,
                    &run.id,
                    "telegram",
                    &format!("Telegram notification failed: {error}"),
                )
                .await;
            }
        }
    }

    async fn prepare_workspace(&self, run: &Run) -> Result<()> {
        let output = PathBuf::from(&run.output_path);
        let session_id = run
            .session_id
            .as_deref()
            .context("run is missing a session reference")?;

        let turn_dir = self.config.session_turn_dir(session_id, &run.id);
        fs::create_dir_all(&turn_dir)
            .with_context(|| format!("creating {}", turn_dir.display()))?;
        fs::create_dir_all(&output).with_context(|| format!("creating {}", output.display()))?;
        if let Some(previous) =
            repo::previous_turn_output(&self.pool, session_id, run.turn_index).await?
        {
            let previous = PathBuf::from(previous);
            if previous.is_dir() {
                copy_previous_site(&previous, &output).with_context(|| {
                    format!(
                        "seeding turn output from the previous site at {}",
                        previous.display()
                    )
                })?;
            }
        }
        session_state::copy_state_to_turn(&self.config, session_id, &run.id)?;

        let input = serde_json::json!({
            "runId": run.id,
            "prompt": run.prompt,
            "model": run.model,
            "sessionId": session_id,
            "turnIndex": run.turn_index,
        });
        fs::write(
            self.config.session_turn_input(session_id, &run.id),
            serde_json::to_vec_pretty(&input)?,
        )
        .with_context(|| format!("writing turn input for run {}", run.id))?;

        if let Some(parent) = PathBuf::from(&run.log_path).parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&run.log_path, b"").context("resetting run log")?;
        Ok(())
    }

    fn container_spec(
        &self,
        run: &Run,
        provider: &ResolvedProvider,
        skill_env: &[(String, String)],
        has_skills: bool,
    ) -> ContainerSpec {
        let attempt_timeout = self
            .config
            .run_timeout
            .as_millis()
            .saturating_sub(30_000)
            .max(10_000);

        let turn = format!("/workspace/.homebase/turns/{}", run.id);
        let input_path = format!("{turn}/input.json");
        let output_path = format!("{turn}/output");

        let mut env = vec![
            ("HOMEBASE_RUN_ID".into(), run.id.clone()),
            ("HOMEBASE_INPUT_PATH".into(), input_path),
            ("HOMEBASE_OUTPUT_DIR".into(), output_path),
            ("OPENAI_BASE_URL".into(), provider.base_url.clone()),
            ("OPENAI_API_KEY".into(), provider.api_key.clone()),
            ("AGENT_PROVIDER_ID".into(), "openai-compatible".into()),
            ("AGENT_MODEL".into(), run.model.clone()),
            ("AGENT_MODEL_VISION".into(), "false".into()),
            ("AGENT_PREWARM".into(), "false".into()),
            ("AGENT_PREWARM_BROWSER".into(), "false".into()),
            (
                "AGENT_SKILL_DIRS".into(),
                if has_skills {
                    "/workspace/.homebase/skills".to_string()
                } else {
                    String::new()
                },
            ),
            ("AGENT_DEFINITION_DIRS".into(), String::new()),
            (
                "AGENT_CONFIG_PATH".into(),
                "/nonexistent/agent.config.json".into(),
            ),
            ("AGENT_WORKSPACE".into(), "/workspace".into()),
            (
                "AGENT_MAX_STEPS".into(),
                self.config.agent_max_steps.to_string(),
            ),
            ("AGENT_MAX_OUTPUT_TOKENS".into(), "16000".into()),
            (
                "AGENT_ATTEMPT_TIMEOUT_MS".into(),
                attempt_timeout.to_string(),
            ),
            ("HOME".into(), "/tmp".into()),
            ("NODE_ENV".into(), "production".into()),
        ];

        env.push(("HOMEBASE_STATE_PATH".into(), format!("{turn}/state.json")));
        env.push((
            "HOMEBASE_STATE_OUT".into(),
            format!("{turn}/state-out.json"),
        ));
        env.extend(skill_env.iter().cloned());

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

        if let Some(session_id) = &run.session_id {
            if self
                .config
                .session_turn_state_out(session_id, &run.id)
                .exists()
            {
                repo::append_event(
                    &self.pool,
                    &run.id,
                    "state",
                    "Unpromoted state output found after restart; previous session state retained",
                )
                .await?;
            }
        }

        Ok(())
    }

    async fn load_run(&self, run_id: &str) -> Result<Run> {
        repo::get_run(&self.pool, run_id)
            .await?
            .with_context(|| format!("run {run_id} not found"))
    }
}

fn spawn_scheduler(orchestrator: Arc<Orchestrator>) {
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = orchestrator.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(2)) => {}
            }
            if let Err(error) = orchestrator.schedule_once().await {
                tracing::warn!(%error, "scheduler tick failed");
            }
        }
    });
}

struct SlotGuard {
    slots: Arc<AtomicUsize>,
    released: bool,
}

impl SlotGuard {
    fn new(slots: Arc<AtomicUsize>) -> Self {
        Self {
            slots,
            released: false,
        }
    }

    fn release(&mut self) {
        if !self.released {
            self.slots.fetch_sub(1, Ordering::SeqCst);
            self.released = true;
        }
    }
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        self.release();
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
            if outcome.site_entry.is_none() {
                let detail = if outcome.site_entry_skipped {
                    "output/index.html exceeds the capture size limit"
                } else if outcome.site_entry_present {
                    "output/index.html could not be captured"
                } else {
                    "output/index.html was not produced by the run"
                };
                let suffix = if outcome.response_exists {
                    " (a text response was captured as a fallback artifact)"
                } else {
                    ""
                };
                *error_message = Some(format!("{detail}{suffix}"));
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

const TURN_HARNESS_FILES: [&str; 4] = [
    "result.json",
    "response.md",
    "transcript.json",
    "trace.json",
];

fn copy_previous_site(from: &Path, to: &Path) -> Result<()> {
    copy_site_dir(from, to, true)
}

fn copy_site_dir(from: &Path, to: &Path, top_level: bool) -> Result<()> {
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        if top_level
            && TURN_HARNESS_FILES
                .iter()
                .any(|harness| name.to_string_lossy() == *harness)
        {
            continue;
        }
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        let target = to.join(&name);
        if file_type.is_dir() {
            fs::create_dir_all(&target)?;
            copy_site_dir(&entry.path(), &target, false)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;
    use crate::db::test_pool;
    use crate::models::{ProviderUpdateInput, RunStatus, Session, SkillSecretsInput};
    use crate::secret::SecretBox;
    use crate::services::fake_docker::FakeDocker;
    use crate::services::skills::SkillService;

    #[test]
    fn copies_the_previous_site_without_harness_files() {
        let temp = TempDir::new().unwrap();
        let from = temp.path().join("from");
        let to = temp.path().join("to");
        fs::create_dir_all(from.join("js")).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("index.html"), b"<h1>site</h1>").unwrap();
        fs::write(from.join("js/app.js"), b"app").unwrap();
        for name in TURN_HARNESS_FILES {
            fs::write(from.join(name), b"harness").unwrap();
        }

        copy_previous_site(&from, &to).unwrap();

        assert_eq!(fs::read(to.join("index.html")).unwrap(), b"<h1>site</h1>");
        assert_eq!(fs::read(to.join("js/app.js")).unwrap(), b"app");
        for name in TURN_HARNESS_FILES {
            assert!(!to.join(name).exists(), "{name} should not be copied");
        }
    }

    struct Harness {
        orchestrator: Arc<Orchestrator>,
        docker: Arc<FakeDocker>,
        pool: sqlx::SqlitePool,
        config: Config,
        skills: Arc<SkillService>,
        _temp: TempDir,
    }

    async fn harness(wait_delay: Duration, exit_code: i64, with_image: bool) -> Harness {
        harness_with(wait_delay, exit_code, with_image, |_| {}).await
    }

    async fn harness_with<F>(
        wait_delay: Duration,
        exit_code: i64,
        with_image: bool,
        configure: F,
    ) -> Harness
    where
        F: FnOnce(&mut Config),
    {
        let temp = TempDir::new().expect("temp dir");
        let mut config = Config::from_env().expect("config");
        config.data_dir = temp.path().to_path_buf();
        config.static_dir = temp.path().join("dist");
        config.max_concurrent_runs = 2;
        config.run_timeout = Duration::from_secs(5);
        config.runtime_image = "test-image:0.1.0".to_string();
        config.keep_containers = false;
        configure(&mut config);

        let pool = test_pool().await;
        let docker = Arc::new(FakeDocker::new());
        docker.set_wait_delay(wait_delay);
        docker.set_exit_code(exit_code);
        docker.set_write_site(true);
        if with_image {
            docker.add_image(&config.runtime_image);
        }

        let secret = Arc::new(SecretBox::from_key([5u8; 32]));
        let provider = Arc::new(ProviderService::new(pool.clone(), secret.clone()));
        provider
            .upsert(ProviderUpdateInput {
                base_url: "https://provider.test/v1".into(),
                model: "test-model".into(),
                api_key: Some("test-key".into()),
            })
            .await
            .expect("provider settings");

        let telegram = TelegramService::new(pool.clone(), secret.clone());
        let skills = Arc::new(SkillService::new(
            Arc::new(config.clone()),
            pool.clone(),
            secret,
        ));
        let orchestrator = Orchestrator::new(
            Arc::new(config.clone()),
            pool.clone(),
            docker.clone(),
            provider,
            skills.clone(),
            telegram,
        );

        Harness {
            orchestrator,
            docker,
            pool,
            config,
            skills,
            _temp: temp,
        }
    }

    async fn queue_turn(harness: &Harness, run_id: &str) -> Run {
        queue_turn_in(harness, &format!("session-{run_id}"), run_id).await
    }

    async fn queue_turn_in(harness: &Harness, session_id: &str, run_id: &str) -> Run {
        if repo::get_session(&harness.pool, session_id)
            .await
            .unwrap()
            .is_none()
        {
            create_session(harness, session_id).await;
        }
        let mut run = session_turn(&harness.config, session_id, run_id);
        run.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &run)
                .await
                .unwrap(),
        );
        harness.orchestrator.enqueue(&run.id).await;
        run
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

    async fn create_session(harness: &Harness, session_id: &str) {
        create_session_with_skills(harness, session_id, &[]).await;
    }

    async fn create_session_with_skills(harness: &Harness, session_id: &str, skills: &[&str]) {
        let now = repo::now();
        repo::insert_session(
            &harness.pool,
            &Session {
                id: session_id.to_string(),
                title: String::new(),
                workspace_path: harness
                    .config
                    .session_workspace(session_id)
                    .to_string_lossy()
                    .to_string(),
                state_path: harness
                    .config
                    .session_state_path(session_id)
                    .to_string_lossy()
                    .to_string(),
                skills: serde_json::to_string(skills).unwrap(),
                task_id: None,
                task_name: String::new(),
                task_instructions: String::new(),
                origin: "user".to_string(),
                created_at: now.clone(),
                updated_at: now,
            },
        )
        .await
        .unwrap();
    }

    fn session_turn(config: &Config, session_id: &str, run_id: &str) -> Run {
        Run {
            id: run_id.to_string(),
            prompt: "session prompt".into(),
            user_prompt: None,
            model: "test-model".into(),
            priority: 0,
            scheduled_task_id: None,
            status: RunStatus::Queued,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: config
                .session_workspace(session_id)
                .to_string_lossy()
                .to_string(),
            output_path: config
                .session_turn_output(session_id, run_id)
                .to_string_lossy()
                .to_string(),
            log_path: config
                .session_turn_log(session_id, run_id)
                .to_string_lossy()
                .to_string(),
            created_at: repo::now(),
            started_at: None,
            finished_at: None,
            session_id: Some(session_id.to_string()),
            turn_index: None,
        }
    }

    #[tokio::test]
    async fn runs_a_container_to_success_and_captures_output() {
        let harness = harness(Duration::ZERO, 0, true).await;
        let run = queue_turn(&harness, "run-success").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        let artifacts = repo::list_artifacts(&harness.pool, &run.id).await.unwrap();
        assert!(artifacts
            .iter()
            .any(|artifact| artifact.relative_path == "index.html"));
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
    async fn runs_a_session_turn_and_promotes_state() {
        let harness = harness(Duration::ZERO, 0, true).await;
        create_session(&harness, "session-success").await;

        let mut run = session_turn(&harness.config, "session-success", "turn-1");
        run.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &run)
                .await
                .unwrap(),
        );

        harness.orchestrator.enqueue(&run.id).await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        assert!(harness
            .config
            .session_state_path("session-success")
            .exists());
        assert!(harness
            .config
            .session_turn_output("session-success", &run.id)
            .join("index.html")
            .exists());

        let specs = harness.docker.specs.lock().unwrap();
        let skill_dirs = specs
            .first()
            .and_then(|spec| {
                spec.env
                    .iter()
                    .find(|(name, _)| name == "AGENT_SKILL_DIRS")
                    .map(|(_, value)| value.as_str())
            })
            .unwrap();
        assert_eq!(skill_dirs, "");
    }

    #[tokio::test]
    async fn seeds_a_follow_up_output_with_the_previous_site() {
        let harness = harness(Duration::ZERO, 0, true).await;
        create_session(&harness, "session-seed").await;

        let mut first = session_turn(&harness.config, "session-seed", "turn-seed-1");
        first.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &first)
                .await
                .unwrap(),
        );
        harness.orchestrator.enqueue(&first.id).await;
        assert_eq!(
            wait_for_terminal(&harness.pool, &first.id).await.status,
            RunStatus::Succeeded
        );

        let first_output = harness
            .config
            .session_turn_output("session-seed", &first.id);
        fs::create_dir_all(first_output.join("assets")).unwrap();
        fs::write(first_output.join("assets/keep.txt"), b"keep me").unwrap();

        let mut second = session_turn(&harness.config, "session-seed", "turn-seed-2");
        second.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &second)
                .await
                .unwrap(),
        );
        harness.orchestrator.enqueue(&second.id).await;
        assert_eq!(
            wait_for_terminal(&harness.pool, &second.id).await.status,
            RunStatus::Succeeded
        );

        let second_output = harness
            .config
            .session_turn_output("session-seed", &second.id);
        assert_eq!(
            fs::read(second_output.join("assets/keep.txt")).unwrap(),
            b"keep me"
        );
        assert!(second_output.join("index.html").is_file());
    }

    #[tokio::test]
    async fn rejects_a_second_turn_for_a_busy_session() {
        let harness = harness(Duration::ZERO, 0, true).await;
        create_session(&harness, "session-queue").await;

        let first = queue_turn_in(&harness, "session-queue", "turn-1").await;
        let second = session_turn(&harness.config, "session-queue", "turn-2");
        let error = repo::insert_session_turn(&harness.pool, &second)
            .await
            .unwrap_err();

        assert!(error.to_string().contains("active or queued turn"));
        assert_eq!(
            repo::get_run(&harness.pool, &first.id)
                .await
                .unwrap()
                .unwrap()
                .status,
            RunStatus::Queued
        );
        assert!(repo::get_run(&harness.pool, &second.id)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn runs_queued_turns_in_fifo_order_across_sessions() {
        let harness = harness_with(Duration::from_millis(40), 0, true, |config| {
            config.max_concurrent_runs = 1;
        })
        .await;

        let first = queue_turn_in(&harness, "session-a", "turn-a").await;
        let second = queue_turn_in(&harness, "session-b", "turn-b").await;

        let first_done = wait_for_terminal(&harness.pool, &first.id).await;
        let second_done = wait_for_terminal(&harness.pool, &second.id).await;
        assert_eq!(first_done.status, RunStatus::Succeeded);
        assert_eq!(second_done.status, RunStatus::Succeeded);

        let specs = harness.docker.specs.lock().unwrap();
        let order = specs
            .iter()
            .filter_map(|spec| spec.labels.get(RUN_ID_LABEL).cloned())
            .collect::<Vec<_>>();
        assert_eq!(order, vec!["turn-a".to_string(), "turn-b".to_string()]);
    }

    #[tokio::test]
    async fn stages_selected_skills_and_injects_their_secrets() {
        let harness = harness(Duration::ZERO, 0, true).await;
        create_session_with_skills(&harness, "session-skills", &["firecrawl"]).await;
        harness
            .skills
            .update_secrets(
                "firecrawl",
                SkillSecretsInput {
                    secrets: HashMap::from([(
                        "FIRECRAWL_API_KEY".to_string(),
                        "fc-test-key".to_string(),
                    )]),
                    clear: Vec::new(),
                    use_key: None,
                },
            )
            .await
            .unwrap();

        let run = queue_turn_in(&harness, "session-skills", "turn-skills").await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;
        assert_eq!(finished.status, RunStatus::Succeeded);

        let staged = harness
            .config
            .session_workspace("session-skills")
            .join(".homebase")
            .join("skills")
            .join("firecrawl")
            .join("SKILL.md");
        assert!(staged.exists());

        let specs = harness.docker.specs.lock().unwrap();
        let spec = specs.first().expect("container spec");
        let env = |key: &str| {
            spec.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(env("AGENT_SKILL_DIRS"), Some("/workspace/.homebase/skills"));
        assert_eq!(env("FIRECRAWL_API_KEY"), Some("fc-test-key"));
    }

    #[tokio::test]
    async fn keyless_firecrawl_runs_without_an_api_key() {
        let harness = harness(Duration::ZERO, 0, true).await;
        create_session_with_skills(&harness, "session-keyless", &["firecrawl"]).await;

        let run = queue_turn_in(&harness, "session-keyless", "turn-keyless").await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        let specs = harness.docker.specs.lock().unwrap();
        assert!(specs
            .first()
            .expect("container spec")
            .env
            .iter()
            .all(|(name, _)| name != "FIRECRAWL_API_KEY"));
    }

    #[tokio::test]
    async fn disabled_firecrawl_key_is_not_injected() {
        let harness = harness(Duration::ZERO, 0, true).await;
        harness
            .skills
            .update_secrets(
                "firecrawl",
                SkillSecretsInput {
                    secrets: HashMap::from([(
                        "FIRECRAWL_API_KEY".to_string(),
                        "fc-test-key".to_string(),
                    )]),
                    use_key: Some(false),
                    clear: Vec::new(),
                },
            )
            .await
            .unwrap();
        create_session_with_skills(&harness, "session-disabled-key", &["firecrawl"]).await;

        let run = queue_turn_in(&harness, "session-disabled-key", "turn-disabled-key").await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        let specs = harness.docker.specs.lock().unwrap();
        assert!(specs
            .first()
            .expect("container spec")
            .env
            .iter()
            .all(|(name, _)| name != "FIRECRAWL_API_KEY"));
    }

    #[tokio::test]
    async fn missing_required_skill_secret_fails_before_container_creation() {
        let harness = harness_with(Duration::ZERO, 0, true, |config| {
            let skills = config.data_dir.join("skills");
            let skill = skills.join("required-skill");
            std::fs::create_dir_all(&skill).unwrap();
            std::fs::write(
                skill.join("SKILL.md"),
                "---\nname: required-skill\ndescription: Required secret test\n---\nbody",
            )
            .unwrap();
            std::fs::write(
                skill.join("skill.json"),
                r#"{"env":[{"name":"REQUIRED_SKILL_KEY","label":"Required skill key","required":true}]}"#,
            )
            .unwrap();
            config.skills_dir = skills;
        })
        .await;
        create_session_with_skills(&harness, "session-missing-skill-key", &["required-skill"])
            .await;

        let run = queue_turn_in(
            &harness,
            "session-missing-skill-key",
            "turn-missing-skill-key",
        )
        .await;
        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished
            .error
            .unwrap_or_default()
            .contains("requires Required skill key"));
        assert!(harness.docker.specs.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn scheduled_runs_wait_behind_interactive_turns() {
        let harness = harness(Duration::from_millis(120), 0, true).await;
        harness.orchestrator.set_max_parallelism(1).await.unwrap();
        harness.orchestrator.set_paused(true).await.unwrap();
        create_session(&harness, "session-scheduled").await;
        create_session(&harness, "session-interactive").await;

        let mut scheduled = session_turn(&harness.config, "session-scheduled", "turn-scheduled");
        scheduled.priority = 10;
        scheduled.scheduled_task_id = Some("schedule-test".into());
        scheduled.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &scheduled)
                .await
                .unwrap(),
        );
        let mut interactive =
            session_turn(&harness.config, "session-interactive", "turn-interactive");
        interactive.turn_index = Some(
            repo::insert_session_turn(&harness.pool, &interactive)
                .await
                .unwrap(),
        );

        harness.orchestrator.set_paused(false).await.unwrap();
        wait_for_status(&harness.pool, &interactive.id, RunStatus::Running).await;
        let waiting = repo::get_run(&harness.pool, &scheduled.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(waiting.status, RunStatus::Queued);

        assert_eq!(
            wait_for_terminal(&harness.pool, &interactive.id)
                .await
                .status,
            RunStatus::Succeeded
        );
        assert_eq!(
            wait_for_terminal(&harness.pool, &scheduled.id).await.status,
            RunStatus::Succeeded
        );
    }

    #[tokio::test]
    async fn starts_different_sessions_in_parallel() {
        let harness = harness_with(Duration::from_millis(300), 0, true, |config| {
            config.max_concurrent_runs = 2;
        })
        .await;

        let first = queue_turn_in(&harness, "session-parallel-a", "turn-a").await;
        let second = queue_turn_in(&harness, "session-parallel-b", "turn-b").await;

        wait_for_status(&harness.pool, &first.id, RunStatus::Running).await;
        wait_for_status(&harness.pool, &second.id, RunStatus::Running).await;
        assert_eq!(harness.docker.specs.lock().unwrap().len(), 2);

        let first_done = wait_for_terminal(&harness.pool, &first.id).await;
        let second_done = wait_for_terminal(&harness.pool, &second.id).await;
        assert_eq!(first_done.status, RunStatus::Succeeded);
        assert_eq!(second_done.status, RunStatus::Succeeded);
    }

    #[tokio::test]
    async fn raising_the_limit_starts_a_waiting_turn() {
        let harness = harness_with(Duration::from_millis(300), 0, true, |config| {
            config.max_concurrent_runs = 1;
        })
        .await;

        let first = queue_turn_in(&harness, "session-limit-a", "turn-a").await;
        let second = queue_turn_in(&harness, "session-limit-b", "turn-b").await;

        wait_for_status(&harness.pool, &first.id, RunStatus::Running).await;
        assert_eq!(
            repo::get_run(&harness.pool, &second.id)
                .await
                .unwrap()
                .unwrap()
                .status,
            RunStatus::Queued
        );

        harness.orchestrator.set_max_parallelism(2).await.unwrap();
        wait_for_status(&harness.pool, &second.id, RunStatus::Running).await;
        assert_eq!(harness.docker.specs.lock().unwrap().len(), 2);

        let first_done = wait_for_terminal(&harness.pool, &first.id).await;
        let second_done = wait_for_terminal(&harness.pool, &second.id).await;
        assert_eq!(first_done.status, RunStatus::Succeeded);
        assert_eq!(second_done.status, RunStatus::Succeeded);
    }

    #[tokio::test]
    async fn pause_stops_new_starts_until_resumed() {
        let harness = harness_with(Duration::ZERO, 0, true, |config| {
            config.max_concurrent_runs = 1;
        })
        .await;
        harness.orchestrator.set_paused(true).await.unwrap();

        let run = queue_turn(&harness, "run-paused").await;
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert_eq!(
            repo::get_run(&harness.pool, &run.id)
                .await
                .unwrap()
                .unwrap()
                .status,
            RunStatus::Queued
        );
        assert!(harness.docker.specs.lock().unwrap().is_empty());

        harness.orchestrator.set_paused(false).await.unwrap();
        let finished = wait_for_terminal(&harness.pool, &run.id).await;
        assert_eq!(finished.status, RunStatus::Succeeded);
    }

    #[tokio::test]
    async fn fails_before_start_when_the_image_is_missing() {
        let harness = harness(Duration::ZERO, 0, false).await;
        let run = queue_turn(&harness, "run-missing-image").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("missing"));
        assert!(harness.docker.specs.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn fails_when_the_site_entry_is_missing() {
        let harness = harness(Duration::ZERO, 0, true).await;
        harness.docker.set_write_site(false);

        let run = queue_turn(&harness, "run-no-site").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished
            .error
            .unwrap()
            .contains("index.html was not produced"));
    }

    #[tokio::test]
    async fn fails_when_the_site_entry_is_too_large() {
        let harness = harness_with(Duration::ZERO, 0, true, |config| {
            config.capture_file_limit_bytes = 5;
        })
        .await;

        let run = queue_turn(&harness, "run-big-site").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished
            .error
            .unwrap()
            .contains("exceeds the capture size limit"));
    }

    #[tokio::test]
    async fn completes_a_lingering_container_after_the_harness_result() {
        let harness = harness(Duration::from_secs(30), 0, true).await;
        let run = queue_turn(&harness, "run-lingering").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Succeeded);
        assert!(finished.error.is_none());
    }

    #[tokio::test]
    async fn cancels_a_running_container() {
        let harness = harness(Duration::from_secs(30), 0, true).await;
        let run = queue_turn(&harness, "run-cancel").await;

        wait_for_status(&harness.pool, &run.id, RunStatus::Running).await;
        harness.orchestrator.cancel(&run.id).await.unwrap();

        let finished = wait_for_terminal(&harness.pool, &run.id).await;
        assert_eq!(finished.status, RunStatus::Cancelled);
    }

    #[tokio::test]
    async fn fails_a_timed_out_run() {
        let harness = harness_with(Duration::from_secs(30), 0, true, |config| {
            config.run_timeout = Duration::from_millis(150);
        })
        .await;
        let run = queue_turn(&harness, "run-timeout").await;

        let finished = wait_for_terminal(&harness.pool, &run.id).await;

        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("wall-clock"));
    }

    #[tokio::test]
    async fn reconcile_fails_an_orphaned_active_run() {
        let harness = harness(Duration::ZERO, 0, true).await;
        let run = queue_turn(&harness, "run-orphan").await;
        sqlx::query(
            "UPDATE runs SET status = 'running', container_id = 'gone-container' WHERE id = ?",
        )
        .bind(&run.id)
        .execute(&harness.pool)
        .await
        .unwrap();

        harness.orchestrator.reconcile().await.unwrap();

        let finished = repo::get_run(&harness.pool, &run.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(finished.status, RunStatus::Failed);
        assert!(finished.error.unwrap().contains("interrupted"));
    }
}
