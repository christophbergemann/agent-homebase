use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::models::{
    CreateTurnInput, Run, RunDto, RunStatus, RunSummaryDto, Session, SessionDetailDto,
    SessionFileDto, SessionFilesDto, SessionListDto, SessionSummaryDto,
};
use crate::repo;
use crate::services::orchestrator::Orchestrator;
use crate::services::provider::ProviderService;
use crate::services::skills::SkillService;

pub const SCHEDULED_PRIORITY: i64 = 10;

pub struct SessionService {
    config: Arc<Config>,
    pool: SqlitePool,
    provider: Arc<ProviderService>,
    orchestrator: Arc<Orchestrator>,
    skills: Arc<SkillService>,
}

impl SessionService {
    pub fn new(
        config: Arc<Config>,
        pool: SqlitePool,
        provider: Arc<ProviderService>,
        orchestrator: Arc<Orchestrator>,
        skills: Arc<SkillService>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            pool,
            provider,
            orchestrator,
            skills,
        })
    }

    pub async fn create(
        &self,
        title: Option<String>,
        skills: Option<Vec<String>>,
        task_id: Option<String>,
    ) -> AppResult<SessionSummaryDto> {
        self.create_with_origin(title, skills, task_id, "user")
            .await
    }

    pub async fn create_with_origin(
        &self,
        title: Option<String>,
        skills: Option<Vec<String>>,
        task_id: Option<String>,
        origin: &str,
    ) -> AppResult<SessionSummaryDto> {
        let task = match task_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(id) => Some(
                repo::get_task(&self.pool, id)
                    .await?
                    .ok_or_else(|| AppError::bad_request(format!("unknown task {id}")))?,
            ),
            None => None,
        };
        let requested_skills = match &task {
            Some(task) if skills.is_none() => Some(crate::models::parse_skill_list(&task.skills)),
            _ => skills,
        };
        let selected_skills = self.skills.validate_selection(requested_skills)?;
        let now = repo::now();
        let id = Uuid::new_v4().to_string();
        let session = Session {
            id: id.clone(),
            title: title.unwrap_or_default().trim().to_string(),
            workspace_path: self
                .config
                .session_workspace(&id)
                .to_string_lossy()
                .to_string(),
            state_path: self
                .config
                .session_state_path(&id)
                .to_string_lossy()
                .to_string(),
            skills: serde_json::to_string(&selected_skills)
                .map_err(|error| AppError::internal(error.to_string()))?,
            task_id: task.as_ref().map(|task| task.id.clone()),
            task_name: task
                .as_ref()
                .map(|task| task.name.clone())
                .unwrap_or_default(),
            task_instructions: task
                .as_ref()
                .map(|task| task.instructions.clone())
                .unwrap_or_default(),
            origin: origin.to_string(),
            created_at: now.clone(),
            updated_at: now,
        };
        repo::insert_session(&self.pool, &session).await?;
        let row = repo::get_session_list_row(&self.pool, &id)
            .await?
            .ok_or_else(|| AppError::internal("created session could not be read"))?;
        Ok(SessionSummaryDto::from(&row))
    }

    pub async fn list(&self) -> AppResult<SessionListDto> {
        let rows = repo::list_sessions(&self.pool).await?;
        Ok(SessionListDto {
            items: rows.iter().map(SessionSummaryDto::from).collect(),
        })
    }

    pub async fn detail(&self, id: &str) -> AppResult<SessionDetailDto> {
        let row = repo::get_session_list_row(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("session {id} not found")))?;
        let turns = repo::list_session_turns(&self.pool, id).await?;
        let mut summary = SessionSummaryDto::from(&row);
        if let Some(queued) = turns.iter().find(|run| run.status == RunStatus::Queued) {
            summary.queued_turn_id = Some(queued.id.clone());
            summary.queued_turn_position = repo::queue_position(&self.pool, &queued.id).await?;
        }
        Ok(SessionDetailDto {
            summary,
            turns: turns.iter().map(RunSummaryDto::from).collect(),
        })
    }

    pub async fn append_turn(&self, session_id: &str, input: CreateTurnInput) -> AppResult<RunDto> {
        self.append_turn_with(session_id, input, 0, None).await
    }

    pub async fn append_scheduled_turn(
        &self,
        session_id: &str,
        prompt: String,
        scheduled_task_id: &str,
    ) -> AppResult<RunDto> {
        self.append_turn_with(
            session_id,
            CreateTurnInput {
                prompt,
                model: None,
            },
            SCHEDULED_PRIORITY,
            Some(scheduled_task_id.to_string()),
        )
        .await
    }

    async fn append_turn_with(
        &self,
        session_id: &str,
        input: CreateTurnInput,
        priority: i64,
        scheduled_task_id: Option<String>,
    ) -> AppResult<RunDto> {
        let user_prompt = input.prompt.trim().to_string();
        if user_prompt.is_empty() {
            return Err(AppError::bad_request("prompt must not be empty"));
        }
        if user_prompt.chars().count() > 100_000 {
            return Err(AppError::bad_request(
                "prompt is too long (maximum 100,000 characters)",
            ));
        }

        let session = repo::get_session(&self.pool, session_id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("session {session_id} not found")))?;

        if repo::session_has_active_turns(&self.pool, session_id).await? {
            return Err(AppError::conflict(
                "this session already has an active or queued turn; wait for it to finish",
            ));
        }

        let settings = self.provider.get_dto().await?;
        if !settings.configured {
            return Err(AppError::conflict(
                "provider settings are required before starting a turn",
            ));
        }
        let model = input
            .model
            .map(|model| model.trim().to_string())
            .filter(|model| !model.is_empty())
            .or_else(|| settings.model.clone())
            .ok_or_else(|| AppError::conflict("no model is configured for this provider"))?;

        let first_turn = repo::count_session_turns(&self.pool, session_id).await? == 0;
        let prompt = if first_turn && !session.task_instructions.trim().is_empty() {
            format!("{}\n\n{}", session.task_instructions.trim(), user_prompt)
        } else {
            user_prompt.clone()
        };
        let composed = prompt != user_prompt;

        let now = repo::now();
        if session.title.trim().is_empty() {
            let title = self
                .provider
                .suggest_session_title(&user_prompt)
                .await
                .unwrap_or_else(|| crate::title::summarize_prompt(&user_prompt));
            repo::update_session_title_if_empty(&self.pool, session_id, &title, &now).await?;
        }

        let run_id = Uuid::new_v4().to_string();
        let run = Run {
            id: run_id.clone(),
            prompt,
            user_prompt: composed.then(|| user_prompt.clone()),
            model,
            priority,
            scheduled_task_id,
            status: RunStatus::Queued,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: session.workspace_path.clone(),
            output_path: self
                .config
                .session_turn_output(session_id, &run_id)
                .to_string_lossy()
                .to_string(),
            log_path: self
                .config
                .session_turn_log(session_id, &run_id)
                .to_string_lossy()
                .to_string(),
            created_at: now,
            started_at: None,
            finished_at: None,
            session_id: Some(session_id.to_string()),
            turn_index: None,
        };

        let turn_index = repo::insert_session_turn(&self.pool, &run)
            .await
            .map_err(|error| {
                if error.to_string().contains("active or queued turn") {
                    AppError::conflict(
                        "this session already has an active or queued turn; wait for it to finish",
                    )
                } else {
                    AppError::Sqlx(error)
                }
            })?;
        let mut run = run;
        run.turn_index = Some(turn_index);
        let position = repo::queue_position(&self.pool, &run.id)
            .await?
            .unwrap_or(1);

        repo::append_event(
            &self.pool,
            &run.id,
            "queue",
            &format!("Queued at position {position}"),
        )
        .await?;
        self.orchestrator.enqueue(&run.id).await;

        let events = repo::list_events(&self.pool, &run.id).await?;
        Ok(RunDto::from_run_with_queue(
            &run,
            events,
            Vec::new(),
            Some(position),
            Some(run.created_at.clone()),
        ))
    }

    pub async fn delete(&self, id: &str) -> AppResult<()> {
        let _session = repo::get_session(&self.pool, id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("session {id} not found")))?;

        if repo::session_has_active_turns(&self.pool, id).await? {
            return Err(AppError::conflict(
                "a session with an active or queued turn cannot be deleted",
            ));
        }

        repo::delete_session(&self.pool, id).await?;
        let dir = self.config.session_dir(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|error| {
                AppError::internal(format!("removing session directory: {error}"))
            })?;
        }
        Ok(())
    }

    pub async fn list_files(&self, session_id: &str) -> AppResult<SessionFilesDto> {
        let dir = self.files_dir(session_id).await?;
        let entries = fs::read_dir(&dir)
            .map_err(|error| AppError::internal(format!("reading session files: {error}")))?;
        let mut items = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(".upload-") {
                continue;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            items.push(file_dto(name, &metadata));
        }
        items.sort_by_key(|item| item.name.to_lowercase());
        Ok(SessionFilesDto { items })
    }

    pub async fn save_file(
        &self,
        session_id: &str,
        name: &str,
        bytes: &[u8],
    ) -> AppResult<SessionFileDto> {
        let name = sanitize_file_name(name)?;
        if bytes.is_empty() {
            return Err(AppError::bad_request("file must not be empty"));
        }
        if bytes.len() as u64 > self.config.session_file_limit_bytes {
            return Err(AppError::bad_request(format!(
                "file exceeds the {} MB per-file limit",
                self.config.session_file_limit_bytes / (1024 * 1024)
            )));
        }

        let dir = self.files_dir(session_id).await?;
        let entries = fs::read_dir(&dir)
            .map_err(|error| AppError::internal(format!("reading session files: {error}")))?;
        let mut count = 0usize;
        let mut used = 0u64;
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with(".upload-") {
                continue;
            }
            if let Ok(metadata) = entry.metadata() {
                if metadata.is_file() {
                    count += 1;
                    used += metadata.len();
                }
            }
        }
        if count >= self.config.session_files_max_count {
            return Err(AppError::bad_request(format!(
                "session already has {count} files; remove one before adding another"
            )));
        }
        if used + bytes.len() as u64 > self.config.session_files_total_limit_bytes {
            return Err(AppError::bad_request(format!(
                "session files exceed the {} MB total limit",
                self.config.session_files_total_limit_bytes / (1024 * 1024)
            )));
        }

        let target_name = unique_file_name(&dir, &name);
        let temp = dir.join(format!(".upload-{}.part", Uuid::new_v4()));
        fs::write(&temp, bytes)
            .map_err(|error| AppError::internal(format!("writing uploaded file: {error}")))?;
        let target = dir.join(&target_name);
        if let Err(error) = fs::rename(&temp, &target) {
            let _ = fs::remove_file(&temp);
            return Err(AppError::internal(format!(
                "storing uploaded file: {error}"
            )));
        }
        let metadata = fs::metadata(&target)
            .map_err(|error| AppError::internal(format!("reading uploaded file: {error}")))?;
        Ok(file_dto(target_name, &metadata))
    }

    pub async fn read_file(&self, session_id: &str, name: &str) -> AppResult<(String, Vec<u8>)> {
        let name = sanitize_file_name(name)?;
        let dir = self.files_dir(session_id).await?;
        let path = existing_regular_file(&dir, &name)?;
        let bytes = fs::read(&path)
            .map_err(|error| AppError::internal(format!("reading session file: {error}")))?;
        Ok((name, bytes))
    }

    pub async fn delete_file(&self, session_id: &str, name: &str) -> AppResult<()> {
        let name = sanitize_file_name(name)?;
        let dir = self.files_dir(session_id).await?;
        let path = existing_regular_file(&dir, &name)?;
        fs::remove_file(&path)
            .map_err(|error| AppError::internal(format!("removing session file: {error}")))
    }

    async fn files_dir(&self, session_id: &str) -> AppResult<PathBuf> {
        let session = repo::get_session(&self.pool, session_id)
            .await?
            .ok_or_else(|| AppError::not_found(format!("session {session_id} not found")))?;
        let dir = PathBuf::from(&session.workspace_path).join("files");
        fs::create_dir_all(&dir)
            .map_err(|error| AppError::internal(format!("creating files directory: {error}")))?;
        Ok(dir)
    }
}

fn existing_regular_file(dir: &Path, name: &str) -> AppResult<PathBuf> {
    let path = dir.join(name);
    let metadata = fs::symlink_metadata(&path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => AppError::not_found(format!("file {name} not found")),
        _ => AppError::internal(format!("inspecting session file: {error}")),
    })?;
    if !metadata.file_type().is_file() {
        return Err(AppError::not_found(format!("file {name} not found")));
    }
    Ok(path)
}

fn file_dto(name: String, metadata: &fs::Metadata) -> SessionFileDto {
    let modified_at = metadata
        .modified()
        .ok()
        .map(|time| DateTime::<Utc>::from(time).to_rfc3339_opts(SecondsFormat::Secs, true))
        .unwrap_or_default();
    SessionFileDto {
        name,
        size_bytes: metadata.len(),
        modified_at,
    }
}

fn sanitize_file_name(raw: &str) -> AppResult<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(AppError::bad_request("file name must not be empty"));
    }
    if raw.contains('/') || raw.contains('\\') {
        return Err(AppError::bad_request(
            "file name must not contain path separators",
        ));
    }
    if raw.chars().any(char::is_control) {
        return Err(AppError::bad_request(
            "file name must not contain control characters",
        ));
    }
    if raw.contains(':') {
        return Err(AppError::bad_request("file name must not contain ':'"));
    }
    let name = raw.trim_end_matches([' ', '.']);
    if name.is_empty() {
        return Err(AppError::bad_request("file name must not be empty"));
    }
    if name.chars().count() > 200 {
        return Err(AppError::bad_request(
            "file name must be at most 200 characters",
        ));
    }
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(AppError::bad_request(
            "file name is reserved on this platform",
        ));
    }
    Ok(name.to_string())
}

fn unique_file_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, extension) = match name.rfind('.') {
        Some(index) if index > 0 => (&name[..index], &name[index..]),
        _ => (name, ""),
    };
    for index in 1..1000 {
        let candidate = format!("{stem} ({index}){extension}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{stem}-{}{extension}", Uuid::new_v4())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn rejects_unsafe_file_names() {
        for name in [
            "",
            "   ",
            "..",
            "../escape.txt",
            "a/b.txt",
            "a\\b.txt",
            "bad\u{7f}.txt",
            "drive:C.txt",
            "CON.txt",
            "lpt1",
        ] {
            assert!(
                sanitize_file_name(name).is_err(),
                "expected {name:?} to be rejected"
            );
        }
        assert_eq!(sanitize_file_name("report.pdf").unwrap(), "report.pdf");
        assert_eq!(sanitize_file_name(" notes.txt ").unwrap(), "notes.txt");
        assert_eq!(
            sanitize_file_name("quarterly report.txt.").unwrap(),
            "quarterly report.txt"
        );
    }

    #[test]
    fn renames_colliding_files() {
        let temp = TempDir::new().unwrap();
        fs::write(temp.path().join("notes.txt"), b"one").unwrap();
        assert_eq!(unique_file_name(temp.path(), "notes.txt"), "notes (1).txt");
        fs::write(temp.path().join("notes (1).txt"), b"two").unwrap();
        assert_eq!(unique_file_name(temp.path(), "notes.txt"), "notes (2).txt");
        assert_eq!(unique_file_name(temp.path(), "fresh.txt"), "fresh.txt");
    }
}
