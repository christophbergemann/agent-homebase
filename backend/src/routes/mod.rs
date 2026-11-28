use std::path::PathBuf;

use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    Artifact, CreateRunInput, DockerHealth, HealthDto, ProviderSettingsDto, ProviderUpdateInput,
    Run, RunDto, RunListDto, RunStatus, RunSummaryDto, TestResultDto,
};
use crate::repo;
use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/settings/provider", get(get_provider).put(put_provider))
        .route("/settings/provider/test", post(test_provider))
        .route("/runs", get(list_runs).post(create_run))
        .route("/runs/{id}", get(get_run).delete(delete_run))
        .route("/runs/{id}/cancel", post(cancel_run))
        .route("/runs/{id}/logs", get(get_logs))
        .route("/runs/{id}/artifacts", get(list_artifacts))
        .route("/runs/{id}/artifacts/{*path}", get(download_artifact))
        .fallback(api_not_found);

    let mut app = Router::new().nest("/api", api);

    if let Some(origin) = &state.config.cors_origin {
        match HeaderValue::from_str(origin) {
            Ok(origin) => {
                app = app.layer(
                    CorsLayer::new()
                        .allow_origin(origin)
                        .allow_methods(Any)
                        .allow_headers(Any),
                );
            }
            Err(error) => {
                tracing::warn!(%origin, %error, "ignoring invalid HOMEBASE_CORS_ORIGIN");
            }
        }
    }

    app = app
        .layer(DefaultBodyLimit::max(1_000_000))
        .layer(TraceLayer::new_for_http());

    let index = state.config.static_index();
    if state.config.static_dir.is_dir() && index.is_file() {
        app = app.fallback(spa_fallback);
    }

    app.with_state(state)
}

async fn spa_fallback(State(state): State<AppState>, uri: Uri) -> Response {
    let dist = &state.config.static_dir;
    let requested = uri.path().trim_start_matches('/');

    if !requested.is_empty() {
        let target = dist.join(requested);
        if let (Ok(root), Ok(canonical)) = (dist.canonicalize(), target.canonicalize()) {
            if canonical.starts_with(&root) && canonical.is_file() {
                if let Ok(bytes) = tokio::fs::read(&canonical).await {
                    let mime = mime_guess::from_path(&canonical)
                        .first_or_octet_stream()
                        .to_string();
                    let mut headers = HeaderMap::new();
                    if let Ok(value) = HeaderValue::from_str(&mime) {
                        headers.insert(header::CONTENT_TYPE, value);
                    }
                    return (headers, bytes).into_response();
                }
            }
        }

        // A missing file with an extension is a real 404, not an SPA route.
        if requested
            .rsplit('/')
            .next()
            .map(|segment| segment.contains('.'))
            .unwrap_or(false)
        {
            return StatusCode::NOT_FOUND.into_response();
        }
    }

    match tokio::fs::read(dist.join("index.html")).await {
        Ok(bytes) => (
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            )],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn health(State(state): State<AppState>) -> Json<HealthDto> {
    let connected = state.docker.ping().await.is_ok();
    let image_present = if connected {
        state
            .docker
            .image_exists(&state.config.runtime_image)
            .await
            .unwrap_or(false)
    } else {
        false
    };

    Json(HealthDto {
        status: if connected && image_present {
            "ok".to_string()
        } else {
            "degraded".to_string()
        },
        version: env!("CARGO_PKG_VERSION").to_string(),
        docker: DockerHealth {
            connected,
            image: state.config.runtime_image.clone(),
            image_present,
        },
    })
}

async fn get_provider(State(state): State<AppState>) -> AppResult<Json<ProviderSettingsDto>> {
    Ok(Json(state.provider.get_dto().await?))
}

async fn put_provider(
    State(state): State<AppState>,
    Json(input): Json<ProviderUpdateInput>,
) -> AppResult<Json<ProviderSettingsDto>> {
    Ok(Json(state.provider.upsert(input).await?))
}

async fn test_provider(State(state): State<AppState>) -> AppResult<Json<TestResultDto>> {
    Ok(Json(state.provider.test_connection().await?))
}

#[derive(Debug, Deserialize)]
struct ListRunsQuery {
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_runs(
    State(state): State<AppState>,
    Query(query): Query<ListRunsQuery>,
) -> AppResult<Json<RunListDto>> {
    let status = match query.status.as_deref() {
        None | Some("") | Some("all") => None,
        Some(value) => Some(value.parse::<RunStatus>().map_err(AppError::bad_request)?),
    };

    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0).max(0);

    let runs = repo::list_runs(&state.pool, status, limit, offset).await?;
    let total = repo::count_runs(&state.pool, status).await?;

    Ok(Json(RunListDto {
        items: runs.iter().map(RunSummaryDto::from).collect(),
        total,
    }))
}

async fn create_run(
    State(state): State<AppState>,
    Json(input): Json<CreateRunInput>,
) -> AppResult<(StatusCode, Json<RunDto>)> {
    let prompt = input.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err(AppError::bad_request("prompt must not be empty"));
    }
    if prompt.chars().count() > 100_000 {
        return Err(AppError::bad_request(
            "prompt is too long (maximum 100,000 characters)",
        ));
    }

    let settings = state.provider.get_dto().await?;
    if !settings.configured {
        return Err(AppError::conflict(
            "provider settings are required before starting a run",
        ));
    }
    let model = input
        .model
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty())
        .or(settings.model)
        .ok_or_else(|| AppError::conflict("no model is configured for this provider"))?;

    let id = Uuid::new_v4().to_string();
    let run = Run {
        id: id.clone(),
        prompt,
        model,
        status: RunStatus::Queued,
        container_id: None,
        exit_code: None,
        error: None,
        workspace_path: state
            .config
            .workspace_dir(&id)
            .to_string_lossy()
            .to_string(),
        output_path: state.config.output_dir(&id).to_string_lossy().to_string(),
        log_path: state.config.log_path(&id).to_string_lossy().to_string(),
        created_at: repo::now(),
        started_at: None,
        finished_at: None,
    };

    repo::insert_run(&state.pool, &run).await?;
    repo::append_event(&state.pool, &id, "status", "Run queued").await?;
    state.orchestrator.enqueue(&id).await;

    let events = repo::list_events(&state.pool, &id).await?;
    Ok((
        StatusCode::CREATED,
        Json(RunDto::from_run(&run, events, Vec::new())),
    ))
}

async fn get_run(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Json<RunDto>> {
    Ok(Json(run_detail(&state, &id).await?))
}

async fn run_detail(state: &AppState, id: &str) -> AppResult<RunDto> {
    let run = repo::get_run(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;
    let events = repo::list_events(&state.pool, id).await?;
    let artifacts = repo::list_artifacts(&state.pool, id).await?;
    Ok(RunDto::from_run(&run, events, artifacts))
}

async fn cancel_run(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Json<RunDto>> {
    let _ = state.orchestrator.cancel(&id).await?;
    Ok(Json(run_detail(&state, &id).await?))
}

async fn delete_run(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    let run = repo::get_run(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;

    if !run.status.is_terminal() {
        return Err(AppError::conflict(
            "active runs cannot be deleted; cancel it first",
        ));
    }

    if let Some(container_id) = &run.container_id {
        let _ = state.docker.remove(container_id).await;
    }

    repo::delete_run(&state.pool, &id).await?;

    let run_dir = state.config.run_dir(&id);
    if run_dir.exists() {
        if let Err(error) = std::fs::remove_dir_all(&run_dir) {
            tracing::warn!(path = %run_dir.display(), %error, "failed to remove run directory");
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn get_logs(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<impl IntoResponse> {
    let run = repo::get_run(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;

    let path = PathBuf::from(&run.log_path);
    let text = match std::fs::read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(AppError::internal(format!("reading logs: {error}"))),
    };

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    Ok((headers, text))
}

async fn list_artifacts(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Json<Vec<Artifact>>> {
    repo::get_run(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;
    Ok(Json(repo::list_artifacts(&state.pool, &id).await?))
}

async fn download_artifact(
    State(state): State<AppState>,
    AxumPath((id, relative_path)): AxumPath<(String, String)>,
) -> AppResult<Response> {
    let run = repo::get_run(&state.pool, &id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;

    let artifacts = repo::list_artifacts(&state.pool, &id).await?;
    let artifact = artifacts
        .iter()
        .find(|artifact| artifact.relative_path == relative_path)
        .ok_or_else(|| AppError::not_found("artifact not found"))?;
    if artifact.skipped {
        return Err(AppError::not_found(
            "artifact was skipped during capture because of size limits",
        ));
    }

    let root = PathBuf::from(&run.output_path);
    let root_canonical = root
        .canonicalize()
        .map_err(|_| AppError::not_found("artifact directory not found"))?;
    let target = root.join(&relative_path);
    let target_canonical = target
        .canonicalize()
        .map_err(|_| AppError::not_found("artifact not found"))?;
    if !target_canonical.starts_with(&root_canonical) || !target_canonical.is_file() {
        return Err(AppError::not_found("artifact not found"));
    }

    let bytes = std::fs::read(&target_canonical)
        .map_err(|error| AppError::internal(format!("reading artifact: {error}")))?;
    let mime = mime_guess::from_path(&target_canonical)
        .first_or_octet_stream()
        .to_string();
    let filename = target_canonical
        .file_name()
        .map(|name| name.to_string_lossy().replace('"', ""))
        .unwrap_or_else(|| "artifact".to_string());

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );

    Ok((headers, bytes).into_response())
}

async fn api_not_found() -> AppError {
    AppError::not_found("API route not found")
}
