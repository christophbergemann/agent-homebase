use std::sync::Arc;

use sqlx::SqlitePool;

use crate::auth::BasicAuth;
use crate::config::Config;
use crate::services::docker::DockerEngine;
use crate::services::orchestrator::Orchestrator;
use crate::services::provider::ProviderService;
use crate::services::schedules::ScheduleService;
use crate::services::sessions::SessionService;
use crate::services::skills::SkillService;
use crate::services::tasks::TaskService;
use crate::services::telegram::TelegramService;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: SqlitePool,
    pub docker: Arc<dyn DockerEngine>,
    pub provider: Arc<ProviderService>,
    pub orchestrator: Arc<Orchestrator>,
    pub sessions: Arc<SessionService>,
    pub skills: Arc<SkillService>,
    pub tasks: Arc<TaskService>,
    pub telegram: Arc<TelegramService>,
    pub schedules: Arc<ScheduleService>,
    pub auth: Option<Arc<BasicAuth>>,
}
