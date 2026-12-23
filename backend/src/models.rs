use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum RunStatus {
    Queued,
    Preparing,
    Starting,
    Running,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }

    pub fn is_active(self) -> bool {
        !self.is_terminal()
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        use RunStatus::*;
        match self {
            Queued => matches!(next, Preparing | Cancelled),
            Preparing => matches!(next, Starting | Failed | Cancelled),
            Starting => matches!(next, Running | Failed | Cancelled),
            Running => matches!(next, Succeeded | Failed | Cancelling),
            Cancelling => matches!(next, Cancelled | Failed),
            Succeeded | Failed | Cancelled => false,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RunStatus::Queued => "queued",
            RunStatus::Preparing => "preparing",
            RunStatus::Starting => "starting",
            RunStatus::Running => "running",
            RunStatus::Cancelling => "cancelling",
            RunStatus::Succeeded => "succeeded",
            RunStatus::Failed => "failed",
            RunStatus::Cancelled => "cancelled",
        }
    }
}

impl std::fmt::Display for RunStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for RunStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "queued" => Ok(RunStatus::Queued),
            "preparing" => Ok(RunStatus::Preparing),
            "starting" => Ok(RunStatus::Starting),
            "running" => Ok(RunStatus::Running),
            "cancelling" => Ok(RunStatus::Cancelling),
            "succeeded" => Ok(RunStatus::Succeeded),
            "failed" => Ok(RunStatus::Failed),
            "cancelled" => Ok(RunStatus::Cancelled),
            other => Err(format!("unknown run status: {other}")),
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct Run {
    pub id: String,
    pub prompt: String,
    pub user_prompt: Option<String>,
    pub model: String,
    pub priority: i64,
    pub scheduled_task_id: Option<String>,
    pub status: RunStatus,
    pub container_id: Option<String>,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub workspace_path: String,
    pub output_path: String,
    pub log_path: String,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub session_id: Option<String>,
    pub turn_index: Option<i64>,
}

#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEvent {
    pub id: i64,
    pub kind: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub relative_path: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub skipped: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct ProviderSettingsRow {
    pub base_url: String,
    pub model: String,
    pub api_key_ciphertext: Vec<u8>,
    pub api_key_nonce: Vec<u8>,
    pub api_key_hint: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelsDto {
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettingsDto {
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub has_api_key: bool,
    pub api_key_hint: Option<String>,
    pub updated_at: Option<String>,
    pub configured: bool,
}

impl ProviderSettingsDto {
    pub fn empty() -> Self {
        Self {
            base_url: None,
            model: None,
            has_api_key: false,
            api_key_hint: None,
            updated_at: None,
            configured: false,
        }
    }

    pub fn from_row(row: &ProviderSettingsRow) -> Self {
        Self {
            base_url: Some(row.base_url.clone()),
            model: Some(row.model.clone()),
            has_api_key: !row.api_key_ciphertext.is_empty(),
            api_key_hint: Some(row.api_key_hint.clone()).filter(|hint| !hint.is_empty()),
            updated_at: Some(row.updated_at.clone()),
            configured: !row.api_key_ciphertext.is_empty(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    pub id: String,
    pub prompt: String,
    pub user_prompt: Option<String>,
    pub model: String,
    pub priority: i64,
    pub scheduled_task_id: Option<String>,
    pub status: RunStatus,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub session_id: Option<String>,
    pub turn_index: Option<i64>,
    pub queue_position: Option<i64>,
    pub enqueued_at: Option<String>,
    pub events: Vec<RunEvent>,
    pub artifacts: Vec<Artifact>,
}

impl RunDto {
    pub fn from_run_with_queue(
        run: &Run,
        events: Vec<RunEvent>,
        artifacts: Vec<Artifact>,
        queue_position: Option<i64>,
        enqueued_at: Option<String>,
    ) -> Self {
        Self {
            id: run.id.clone(),
            prompt: run.prompt.clone(),
            user_prompt: run.user_prompt.clone(),
            model: run.model.clone(),
            priority: run.priority,
            scheduled_task_id: run.scheduled_task_id.clone(),
            status: run.status,
            exit_code: run.exit_code,
            error: run.error.clone(),
            created_at: run.created_at.clone(),
            started_at: run.started_at.clone(),
            finished_at: run.finished_at.clone(),
            session_id: run.session_id.clone(),
            turn_index: run.turn_index,
            queue_position,
            enqueued_at,
            events,
            artifacts,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummaryDto {
    pub id: String,
    pub prompt: String,
    pub user_prompt: Option<String>,
    pub model: String,
    pub priority: i64,
    pub scheduled_task_id: Option<String>,
    pub status: RunStatus,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub session_id: Option<String>,
    pub turn_index: Option<i64>,
    pub queue_position: Option<i64>,
    pub enqueued_at: Option<String>,
}

impl RunSummaryDto {
    pub fn from_run(run: &Run) -> Self {
        Self {
            id: run.id.clone(),
            prompt: run.prompt.clone(),
            user_prompt: run.user_prompt.clone(),
            model: run.model.clone(),
            priority: run.priority,
            scheduled_task_id: run.scheduled_task_id.clone(),
            status: run.status,
            exit_code: run.exit_code,
            error: run.error.clone(),
            created_at: run.created_at.clone(),
            started_at: run.started_at.clone(),
            finished_at: run.finished_at.clone(),
            session_id: run.session_id.clone(),
            turn_index: run.turn_index,
            queue_position: None,
            enqueued_at: None,
        }
    }

    pub fn from_run_with_queue(run: &Run, queue_position: i64, enqueued_at: String) -> Self {
        let mut dto = Self::from_run(run);
        dto.queue_position = Some(queue_position);
        dto.enqueued_at = Some(enqueued_at);
        dto
    }
}

impl From<&Run> for RunSummaryDto {
    fn from(run: &Run) -> Self {
        Self::from_run(run)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunListDto {
    pub items: Vec<RunSummaryDto>,
    pub total: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSessionInput {
    pub title: Option<String>,
    pub skills: Option<Vec<String>>,
    pub task_id: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct SkillSecretRow {
    pub env_name: String,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub hint: String,
    pub enabled: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSecretDto {
    pub name: String,
    pub label: String,
    pub required: bool,
    pub configured: bool,
    pub enabled: bool,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDto {
    pub name: String,
    pub description: String,
    pub configured: bool,
    pub use_key: bool,
    pub secrets: Vec<SkillSecretDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSecretsInput {
    #[serde(default)]
    pub secrets: HashMap<String, String>,
    #[serde(default)]
    pub clear: Vec<String>,
    pub use_key: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTurnInput {
    pub prompt: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUpdateInput {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResultDto {
    pub ok: bool,
    pub latency_ms: u64,
    pub status: Option<u16>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub skills: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub skills: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&Task> for TaskDto {
    fn from(task: &Task) -> Self {
        Self {
            id: task.id.clone(),
            name: task.name.clone(),
            description: task.description.clone(),
            instructions: task.instructions.clone(),
            skills: parse_skill_list(&task.skills),
            created_at: task.created_at.clone(),
            updated_at: task.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskListDto {
    pub items: Vec<TaskDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInput {
    pub name: String,
    pub description: Option<String>,
    pub instructions: String,
    pub skills: Option<Vec<String>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ScheduledTaskRow {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub skills: String,
    pub schedule_kind: String,
    pub interval_minutes: Option<i64>,
    pub at_time: Option<String>,
    pub enabled: i64,
    pub telegram_mode: String,
    pub telegram_focus: String,
    pub session_id: Option<String>,
    pub next_run_at: Option<String>,
    pub last_run_at: Option<String>,
    pub last_error: Option<String>,
    pub last_status: Option<RunStatus>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTaskDto {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub skills: Vec<String>,
    pub schedule_kind: String,
    pub interval_minutes: Option<i64>,
    pub at_time: Option<String>,
    pub enabled: bool,
    pub telegram_mode: String,
    pub telegram_focus: String,
    pub session_id: Option<String>,
    pub next_run_at: Option<String>,
    pub last_run_at: Option<String>,
    pub last_status: Option<RunStatus>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&ScheduledTaskRow> for ScheduledTaskDto {
    fn from(row: &ScheduledTaskRow) -> Self {
        Self {
            id: row.id.clone(),
            name: row.name.clone(),
            prompt: row.prompt.clone(),
            skills: parse_skill_list(&row.skills),
            schedule_kind: row.schedule_kind.clone(),
            interval_minutes: row.interval_minutes,
            at_time: row.at_time.clone(),
            enabled: row.enabled != 0,
            telegram_mode: row.telegram_mode.clone(),
            telegram_focus: row.telegram_focus.clone(),
            session_id: row.session_id.clone(),
            next_run_at: row.next_run_at.clone(),
            last_run_at: row.last_run_at.clone(),
            last_status: row.last_status,
            last_error: row.last_error.clone(),
            created_at: row.created_at.clone(),
            updated_at: row.updated_at.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTaskListDto {
    pub items: Vec<ScheduledTaskDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTaskInput {
    pub name: String,
    pub prompt: String,
    pub skills: Option<Vec<String>>,
    pub schedule_kind: String,
    pub interval_minutes: Option<i64>,
    pub at_time: Option<String>,
    pub enabled: Option<bool>,
    pub telegram_mode: Option<String>,
    pub telegram_focus: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TelegramSettingsRow {
    pub bot_token_ciphertext: Vec<u8>,
    pub bot_token_nonce: Vec<u8>,
    pub bot_token_hint: String,
    pub chat_id: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelegramSettingsDto {
    pub chat_id: String,
    pub has_bot_token: bool,
    pub bot_token_hint: Option<String>,
    pub configured: bool,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelegramUpdateInput {
    pub bot_token: Option<String>,
    pub chat_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelegramTestResultDto {
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub workspace_path: String,
    pub state_path: String,
    pub skills: String,
    pub task_id: Option<String>,
    pub task_name: String,
    pub task_instructions: String,
    pub origin: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct SessionListRow {
    pub id: String,
    pub title: String,
    pub skills: String,
    pub task_id: Option<String>,
    pub task_name: String,
    pub origin: String,
    pub created_at: String,
    pub updated_at: String,
    pub turn_count: i64,
    pub last_activity: Option<String>,
    pub has_active_turn: bool,
    pub latest_turn_id: Option<String>,
    pub latest_turn_status: Option<RunStatus>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummaryDto {
    pub id: String,
    pub title: String,
    pub turn_count: i64,
    pub last_activity: Option<String>,
    pub has_active_turn: bool,
    pub latest_turn_id: Option<String>,
    pub latest_turn_status: Option<RunStatus>,
    pub queued_turn_id: Option<String>,
    pub queued_turn_position: Option<i64>,
    pub skills: Vec<String>,
    pub task_id: Option<String>,
    pub task_name: Option<String>,
    pub origin: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<&SessionListRow> for SessionSummaryDto {
    fn from(row: &SessionListRow) -> Self {
        Self {
            id: row.id.clone(),
            title: if row.title.trim().is_empty() {
                "Untitled session".to_string()
            } else {
                row.title.clone()
            },
            turn_count: row.turn_count,
            last_activity: row.last_activity.clone(),
            has_active_turn: row.has_active_turn,
            latest_turn_id: row.latest_turn_id.clone(),
            latest_turn_status: row.latest_turn_status,
            queued_turn_id: None,
            queued_turn_position: None,
            skills: parse_skill_list(&row.skills),
            task_id: row.task_id.clone(),
            task_name: Some(row.task_name.clone()).filter(|name| !name.trim().is_empty()),
            origin: row.origin.clone(),
            created_at: row.created_at.clone(),
            updated_at: row.updated_at.clone(),
        }
    }
}

pub fn parse_skill_list(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDetailDto {
    #[serde(flatten)]
    pub summary: SessionSummaryDto,
    pub turns: Vec<RunSummaryDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionListDto {
    pub items: Vec<SessionSummaryDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionFileDto {
    pub name: String,
    pub size_bytes: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionFilesDto {
    pub items: Vec<SessionFileDto>,
}

#[derive(Debug, Clone, FromRow)]
pub struct QueueEntryRow {
    pub run_id: String,
    pub session_id: String,
    pub enqueued_at: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct SchedulerStateRow {
    pub paused: i64,
    pub max_parallelism: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntryDto {
    pub position: i64,
    pub run: RunSummaryDto,
    pub session_id: String,
    pub enqueued_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatusDto {
    pub paused: bool,
    pub max_parallelism: i64,
    pub running_count: i64,
    pub slots_available: i64,
    pub queued: Vec<QueueEntryDto>,
    pub running: Vec<RunSummaryDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSettingsInput {
    pub max_parallelism: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthDto {
    pub status: String,
    pub version: String,
    pub docker: DockerHealth,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerHealth {
    pub connected: bool,
    pub image: String,
    pub image_present: bool,
}
