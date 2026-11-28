use std::sync::Arc;

use anyhow::Context;
use tracing_subscriber::EnvFilter;

mod config;
mod db;
mod error;
mod models;
mod repo;
mod routes;
mod secret;
mod services;
mod state;

use crate::config::Config;
use crate::secret::SecretBox;
use crate::services::docker::{BollardDocker, DockerEngine};
use crate::services::orchestrator::Orchestrator;
use crate::services::provider::ProviderService;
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

    let config = Arc::new(Config::from_env()?);
    tracing::info!(
        bind = %config.bind,
        data_dir = %config.data_dir.display(),
        image = %config.runtime_image,
        "starting agent homebase"
    );

    let pool = db::connect(&config).await.context("database setup")?;
    let secret = Arc::new(SecretBox::load_or_create(&config)?);
    let docker: Arc<dyn DockerEngine> = Arc::new(BollardDocker::connect()?);
    let provider = Arc::new(ProviderService::new(pool.clone(), secret));
    let orchestrator = Orchestrator::new(
        config.clone(),
        pool.clone(),
        docker.clone(),
        provider.clone(),
    );

    if let Err(error) = orchestrator.reconcile().await {
        tracing::warn!(%error, "startup reconciliation did not complete cleanly");
    }

    let state = AppState {
        config: config.clone(),
        pool,
        docker,
        provider,
        orchestrator,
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
