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
    pub model: String,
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
    pub model: String,
    pub status: RunStatus,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub events: Vec<RunEvent>,
    pub artifacts: Vec<Artifact>,
}

impl RunDto {
    pub fn from_run(run: &Run, events: Vec<RunEvent>, artifacts: Vec<Artifact>) -> Self {
        Self {
            id: run.id.clone(),
            prompt: run.prompt.clone(),
            model: run.model.clone(),
            status: run.status,
            exit_code: run.exit_code,
            error: run.error.clone(),
            created_at: run.created_at.clone(),
            started_at: run.started_at.clone(),
            finished_at: run.finished_at.clone(),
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
    pub model: String,
    pub status: RunStatus,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

impl From<&Run> for RunSummaryDto {
    fn from(run: &Run) -> Self {
        Self {
            id: run.id.clone(),
            prompt: run.prompt.clone(),
            model: run.model.clone(),
            status: run.status,
            exit_code: run.exit_code,
            error: run.error.clone(),
            created_at: run.created_at.clone(),
            started_at: run.started_at.clone(),
            finished_at: run.finished_at.clone(),
        }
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
pub struct CreateRunInput {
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
