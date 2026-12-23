use std::sync::Arc;

use anyhow::Context;
use tracing_subscriber::EnvFilter;

mod auth;
mod config;
mod db;
mod error;
mod models;
mod repo;
mod routes;
mod secret;
mod services;
mod state;
mod title;

use crate::auth::BasicAuth;
use crate::config::Config;
use crate::secret::SecretBox;
use crate::services::docker::{BollardDocker, DockerEngine};
use crate::services::orchestrator::Orchestrator;
use crate::services::provider::ProviderService;
use crate::services::schedules::ScheduleService;
use crate::services::sessions::SessionService;
use crate::services::skills::SkillService;
use crate::services::tasks::TaskService;
use crate::services::telegram::TelegramService;
use crate::state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,homebase_backend=debug".into()),
        )
        .compact()
        .init();

    if std::env::args().skip(1).any(|arg| arg == "--expose") {
        std::env::set_var("HOMEBASE_EXPOSE", "true");
    }

    let config = Arc::new(Config::from_env()?);
    let auth = config
        .auth_password
        .as_ref()
        .map(|password| Arc::new(BasicAuth::new(&config.auth_username, password)));
    tracing::info!(
        bind = %config.bind,
        data_dir = %config.data_dir.display(),
        image = %config.runtime_image,
        auth = auth.is_some(),
        "starting agent homebase"
    );
    if config.expose {
        tracing::warn!(
            bind = %config.bind,
            "exposed mode is enabled; HTTP Basic auth protects all routes"
        );
    }

    let pool = db::connect(&config).await.context("database setup")?;
    repo::migrate_legacy_data(&pool, &config)
        .await
        .context("migrating legacy run data")?;
    let secret = Arc::new(SecretBox::load_or_create(&config)?);
    let docker: Arc<dyn DockerEngine> = Arc::new(BollardDocker::connect()?);
    let provider = Arc::new(ProviderService::new(pool.clone(), secret.clone()));
    let telegram = TelegramService::new(pool.clone(), secret.clone());
    let skills = Arc::new(SkillService::new(
        config.clone(),
        pool.clone(),
        secret.clone(),
    ));
    let orchestrator = Orchestrator::new(
        config.clone(),
        pool.clone(),
        docker.clone(),
        provider.clone(),
        skills.clone(),
        telegram.clone(),
    );
    let sessions = SessionService::new(
        config.clone(),
        pool.clone(),
        provider.clone(),
        orchestrator.clone(),
        skills.clone(),
    );
    let tasks = TaskService::new(pool.clone(), skills.clone());
    let schedules = ScheduleService::new(
        pool.clone(),
        sessions.clone(),
        skills.clone(),
        telegram.clone(),
    );

    if let Err(error) = orchestrator.reconcile().await {
        tracing::warn!(%error, "startup reconciliation did not complete cleanly");
    }
    schedules.start();

    let state = AppState {
        config: config.clone(),
        pool,
        docker,
        provider,
        orchestrator,
        sessions,
        skills,
        tasks,
        telegram,
        schedules,
        auth,
    };

    let app = routes::router(state);
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("binding {}", config.bind))?;

    tracing::info!("listening on http://{}", config.bind);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to install Ctrl+C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}
