use std::sync::Arc;

use sqlx::SqlitePool;

use crate::config::Config;
use crate::services::docker::DockerEngine;
use crate::services::orchestrator::Orchestrator;
use crate::services::provider::ProviderService;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: SqlitePool,
    pub docker: Arc<dyn DockerEngine>,
    pub provider: Arc<ProviderService>,
    pub orchestrator: Arc<Orchestrator>,
}
