use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode, Uri};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::error::{AppError, AppResult};
use crate::models::{
    Artifact, CreateSessionInput, CreateTurnInput, DockerHealth, HealthDto, ProviderModelsDto,
    ProviderSettingsDto, ProviderUpdateInput, QueueSettingsInput, QueueStatusDto, Run, RunDto,
    RunListDto, RunStatus, RunSummaryDto, ScheduledTaskDto, ScheduledTaskInput,
    ScheduledTaskListDto, SessionDetailDto, SessionFileDto, SessionFilesDto, SessionListDto,
    SessionSummaryDto, SkillDto, SkillSecretsInput, TaskDto, TaskInput, TaskListDto,
    TelegramSettingsDto, TelegramTestResultDto, TelegramUpdateInput, TestResultDto,
};
use crate::repo;
use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let upload_limit = state.config.session_file_limit_bytes.min(usize::MAX as u64) as usize;
    let api = Router::new()
        .route("/health", get(health))
        .route("/settings/provider", get(get_provider).put(put_provider))
        .route("/settings/provider/test", post(test_provider))
        .route("/settings/provider/models", get(get_provider_models))
        .route("/settings/telegram", get(get_telegram).put(put_telegram))
        .route("/settings/telegram/test", post(test_telegram))
        .route("/skills", get(list_skills))
        .route("/skills/{name}/secrets", put(update_skill_secrets))
        .route("/tasks", get(list_tasks).post(create_task))
        .route("/tasks/{id}", put(update_task).delete(delete_task))
        .route("/schedules", get(list_schedules).post(create_schedule))
        .route(
            "/schedules/{id}",
            put(update_schedule).delete(delete_schedule),
        )
        .route("/schedules/{id}/run", post(run_schedule))
        .route("/sessions", get(list_sessions).post(create_session))
        .route("/sessions/{id}", get(get_session).delete(delete_session))
        .route("/sessions/{id}/turns", post(create_turn))
        .route(
            "/sessions/{id}/files",
            get(list_session_files)
                .post(upload_session_file)
                .layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route(
            "/sessions/{id}/files/{name}",
            get(download_session_file).delete(delete_session_file),
        )
        .route("/queue", get(get_queue))
        .route("/queue/settings", put(update_queue_settings))
        .route("/queue/pause", post(pause_queue))
        .route("/queue/resume", post(resume_queue))
        .route("/runs", get(list_runs))
        .route("/runs/{id}", get(get_run).delete(delete_run))
        .route("/runs/{id}/cancel", post(cancel_run))
        .route("/runs/{id}/logs", get(get_logs))
        .route("/runs/{id}/artifacts", get(list_artifacts))
        .route("/runs/{id}/artifacts/{*path}", get(download_artifact))
        .route("/runs/{id}/site", get(get_site_root))
        .route("/runs/{id}/site/", get(get_site_root))
        .route("/runs/{id}/site/{*path}", get(get_site_file))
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

    app = app.layer(middleware::from_fn_with_state(
        state.auth.clone(),
        crate::auth::require_basic_auth,
    ));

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

async fn get_provider_models(State(state): State<AppState>) -> AppResult<Json<ProviderModelsDto>> {
    Ok(Json(ProviderModelsDto {
        items: state.provider.list_models().await?,
    }))
}

async fn list_skills(State(state): State<AppState>) -> AppResult<Json<Vec<SkillDto>>> {
    Ok(Json(state.skills.list().await?))
}

async fn list_tasks(State(state): State<AppState>) -> AppResult<Json<TaskListDto>> {
    Ok(Json(state.tasks.list().await?))
}

async fn create_task(
    State(state): State<AppState>,
    Json(input): Json<TaskInput>,
) -> AppResult<(StatusCode, Json<TaskDto>)> {
    Ok((StatusCode::CREATED, Json(state.tasks.create(input).await?)))
}

async fn update_task(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(input): Json<TaskInput>,
) -> AppResult<Json<TaskDto>> {
    Ok(Json(state.tasks.update(&id, input).await?))
}

async fn delete_task(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    state.tasks.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_telegram(State(state): State<AppState>) -> AppResult<Json<TelegramSettingsDto>> {
    Ok(Json(state.telegram.get_dto().await?))
}

async fn put_telegram(
    State(state): State<AppState>,
    Json(input): Json<TelegramUpdateInput>,
) -> AppResult<Json<TelegramSettingsDto>> {
    Ok(Json(state.telegram.upsert(input).await?))
}

async fn test_telegram(State(state): State<AppState>) -> AppResult<Json<TelegramTestResultDto>> {
    Ok(Json(state.telegram.send_test().await?))
}

async fn list_schedules(State(state): State<AppState>) -> AppResult<Json<ScheduledTaskListDto>> {
    Ok(Json(state.schedules.list().await?))
}

async fn create_schedule(
    State(state): State<AppState>,
    Json(input): Json<ScheduledTaskInput>,
) -> AppResult<(StatusCode, Json<ScheduledTaskDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(state.schedules.create(input).await?),
    ))
}

async fn update_schedule(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(input): Json<ScheduledTaskInput>,
) -> AppResult<Json<ScheduledTaskDto>> {
    Ok(Json(state.schedules.update(&id, input).await?))
}

async fn delete_schedule(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    state.schedules.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn run_schedule(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<(StatusCode, Json<RunDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(state.schedules.run_now(&id).await?),
    ))
}

async fn update_skill_secrets(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
    Json(input): Json<SkillSecretsInput>,
) -> AppResult<Json<SkillDto>> {
    Ok(Json(state.skills.update_secrets(&name, input).await?))
}

async fn create_session(
    State(state): State<AppState>,
    Json(input): Json<CreateSessionInput>,
) -> AppResult<(StatusCode, Json<SessionSummaryDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(
            state
                .sessions
                .create(input.title, input.skills, input.task_id)
                .await?,
        ),
    ))
}

async fn list_sessions(State(state): State<AppState>) -> AppResult<Json<SessionListDto>> {
    Ok(Json(state.sessions.list().await?))
}

async fn get_session(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Json<SessionDetailDto>> {
    Ok(Json(state.sessions.detail(&id).await?))
}

async fn delete_session(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<StatusCode> {
    state.sessions.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct SessionFileQuery {
    name: String,
}

async fn list_session_files(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Json<SessionFilesDto>> {
    Ok(Json(state.sessions.list_files(&id).await?))
}

async fn upload_session_file(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<SessionFileQuery>,
    body: Bytes,
) -> AppResult<(StatusCode, Json<SessionFileDto>)> {
    let file = state.sessions.save_file(&id, &query.name, &body).await?;
    Ok((StatusCode::CREATED, Json(file)))
}

async fn download_session_file(
    State(state): State<AppState>,
    AxumPath((id, name)): AxumPath<(String, String)>,
) -> AppResult<Response> {
    let (name, bytes) = state.sessions.read_file(&id, &name).await?;
    let mime = mime_guess::from_path(&name).first_or_octet_stream();
    let content_type = HeaderValue::from_str(mime.as_ref())
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment"),
            ),
        ],
        bytes,
    )
        .into_response())
}

async fn delete_session_file(
    State(state): State<AppState>,
    AxumPath((id, name)): AxumPath<(String, String)>,
) -> AppResult<StatusCode> {
    state.sessions.delete_file(&id, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_turn(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(input): Json<CreateTurnInput>,
) -> AppResult<(StatusCode, Json<RunDto>)> {
    let turn = state.sessions.append_turn(&id, input).await?;
    Ok((StatusCode::CREATED, Json(turn)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListRunsQuery {
    status: Option<String>,
    session_id: Option<String>,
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

    let runs = repo::list_runs(
        &state.pool,
        status,
        query.session_id.as_deref(),
        limit,
        offset,
    )
    .await?;
    let total = repo::count_runs(&state.pool, status, query.session_id.as_deref()).await?;
    let queue_entries = repo::list_queue_entries(&state.pool).await?;
    let mut queue_positions: HashMap<String, (i64, String)> = HashMap::new();
    let mut position = 0i64;
    for entry in queue_entries {
        match repo::get_run(&state.pool, &entry.run_id).await? {
            Some(run) if run.status == RunStatus::Queued => {
                position += 1;
                queue_positions.insert(entry.run_id, (position, entry.enqueued_at));
            }
            _ => {}
        }
    }

    Ok(Json(RunListDto {
        items: runs
            .iter()
            .map(|run| match queue_positions.get(&run.id) {
                Some((position, enqueued_at)) => {
                    RunSummaryDto::from_run_with_queue(run, *position, enqueued_at.clone())
                }
                None => RunSummaryDto::from(run),
            })
            .collect(),
        total,
    }))
}

async fn get_queue(State(state): State<AppState>) -> AppResult<Json<QueueStatusDto>> {
    Ok(Json(state.orchestrator.queue_status().await?))
}

async fn update_queue_settings(
    State(state): State<AppState>,
    Json(input): Json<QueueSettingsInput>,
) -> AppResult<Json<QueueStatusDto>> {
    Ok(Json(
        state
            .orchestrator
            .set_max_parallelism(input.max_parallelism)
            .await?,
    ))
}

async fn pause_queue(State(state): State<AppState>) -> AppResult<Json<QueueStatusDto>> {
    Ok(Json(state.orchestrator.set_paused(true).await?))
}

async fn resume_queue(State(state): State<AppState>) -> AppResult<Json<QueueStatusDto>> {
    Ok(Json(state.orchestrator.set_paused(false).await?))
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
    let (queue_position, enqueued_at) = if run.status == RunStatus::Queued {
        let entry = repo::get_queue_entry(&state.pool, id).await?;
        (
            repo::queue_position(&state.pool, id).await?,
            entry.map(|entry| entry.enqueued_at),
        )
    } else {
        (None, None)
    };
    Ok(RunDto::from_run_with_queue(
        &run,
        events,
        artifacts,
        queue_position,
        enqueued_at,
    ))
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

    let session_id = run
        .session_id
        .as_deref()
        .ok_or_else(|| AppError::internal("run is missing its session reference"))?;
    let turn_dir = state.config.session_turn_dir(session_id, &id);
    if turn_dir.exists() {
        if let Err(error) = std::fs::remove_dir_all(&turn_dir) {
            tracing::warn!(path = %turn_dir.display(), %error, "failed to remove turn directory");
        }
    }
    let log_path = PathBuf::from(&run.log_path);
    if log_path.exists() {
        if let Err(error) = std::fs::remove_file(&log_path) {
            tracing::warn!(path = %log_path.display(), %error, "failed to remove turn log");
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

const SITE_CSP: &str = "sandbox allow-scripts allow-downloads; default-src 'none'; script-src 'self' https: 'unsafe-inline' 'unsafe-eval' data: blob:; style-src 'self' https: 'unsafe-inline'; img-src 'self' https: data: blob:; font-src 'self' https: data:; media-src 'self' https: data: blob:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

async fn get_site_root(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> AppResult<Response> {
    site_response(&state, &id, "").await
}

async fn get_site_file(
    State(state): State<AppState>,
    AxumPath((id, path)): AxumPath<(String, String)>,
) -> AppResult<Response> {
    site_response(&state, &id, &path).await
}

async fn site_response(state: &AppState, id: &str, path: &str) -> AppResult<Response> {
    let run = repo::get_run(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::not_found(format!("run {id} not found")))?;
    let artifacts = repo::list_artifacts(&state.pool, id).await?;
    let (headers, bytes) = build_site_response(&run, &artifacts, path)?;
    Ok((headers, bytes).into_response())
}

fn build_site_response(
    run: &Run,
    artifacts: &[Artifact],
    requested: &str,
) -> AppResult<(HeaderMap, Vec<u8>)> {
    if !run.status.is_terminal() {
        return Err(AppError::conflict(
            "the site is available only after the run finishes",
        ));
    }

    let entry = find_site_file(artifacts, "index.html")
        .ok_or_else(|| AppError::not_found("site entry is not available"))?;
    let relative = resolve_site_path(requested, artifacts, &entry.relative_path)?;

    let root = PathBuf::from(&run.output_path);
    let root_canonical = root
        .canonicalize()
        .map_err(|_| AppError::not_found("site output is not available"))?;
    let target = root.join(&relative);
    let target_canonical = target
        .canonicalize()
        .map_err(|_| AppError::not_found("site file not found"))?;
    if !target_canonical.starts_with(&root_canonical) || !target_canonical.is_file() {
        return Err(AppError::not_found("site file not found"));
    }

    let bytes = std::fs::read(&target_canonical)
        .map_err(|error| AppError::internal(format!("reading site file: {error}")))?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&site_content_type(&relative))
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(SITE_CSP),
    );
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // The preview iframe is sandboxed without same-origin, so its document has an opaque
    // origin. Module scripts and fetches from that origin need CORS permission even for
    // same-URL files, and the sandbox prevents credentialed access.
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, HEAD, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("*"),
    );
    headers.insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("cross-origin"),
    );

    Ok((headers, bytes))
}

fn resolve_site_path(requested: &str, artifacts: &[Artifact], entry: &str) -> AppResult<String> {
    let raw = requested.trim();
    if raw.is_empty() {
        return Ok(entry.to_string());
    }
    if raw.starts_with('/') || raw.contains('\\') || raw.contains('\0') {
        return Err(AppError::not_found("invalid site path"));
    }

    let path = Path::new(raw);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir
                    | Component::CurDir
                    | Component::RootDir
                    | Component::Prefix(_)
            )
        })
    {
        return Err(AppError::not_found("invalid site path"));
    }

    let normalized = raw.trim_end_matches('/');
    if normalized.is_empty() {
        return Ok(entry.to_string());
    }

    if let Some(artifact) = find_site_file(artifacts, normalized) {
        return Ok(artifact.relative_path.clone());
    }

    let directory_index = format!("{normalized}/index.html");
    if let Some(artifact) = find_site_file(artifacts, &directory_index) {
        return Ok(artifact.relative_path.clone());
    }

    let last_segment = normalized.rsplit('/').next().unwrap_or(normalized);
    if !last_segment.contains('.') {
        return Ok(entry.to_string());
    }

    Err(AppError::not_found("site file not found"))
}

fn find_site_file<'a>(artifacts: &'a [Artifact], relative_path: &str) -> Option<&'a Artifact> {
    artifacts.iter().find(|artifact| {
        !artifact.skipped && artifact.relative_path.eq_ignore_ascii_case(relative_path)
    })
}

fn site_content_type(path: &str) -> String {
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        "html" | "htm" => "text/html; charset=utf-8".to_string(),
        "js" | "mjs" => "text/javascript; charset=utf-8".to_string(),
        "css" => "text/css; charset=utf-8".to_string(),
        "json" => "application/json".to_string(),
        "svg" => "image/svg+xml".to_string(),
        "wasm" => "application/wasm".to_string(),
        _ => mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Artifact, Run, RunStatus};
    use crate::repo::now;
    use crate::secret::SecretBox;
    use crate::services::fake_docker::FakeDocker;
    use crate::services::orchestrator::Orchestrator;
    use crate::services::provider::ProviderService;
    use base64::Engine as _;

    use crate::auth::BasicAuth;
    use crate::services::schedules::ScheduleService;
    use crate::services::sessions::SessionService;
    use crate::services::skills::SkillService;
    use crate::services::tasks::TaskService;
    use crate::services::telegram::TelegramService;
    use crate::state::AppState;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use std::sync::Arc;
    use tempfile::TempDir;
    use tower::ServiceExt;

    fn artifact(relative_path: &str, skipped: bool) -> Artifact {
        Artifact {
            relative_path: relative_path.to_string(),
            size_bytes: 1,
            sha256: "hash".to_string(),
            skipped,
        }
    }

    fn fixture(status: RunStatus) -> (TempDir, Run, Vec<Artifact>) {
        let temp = TempDir::new().expect("temp");
        let output = temp.path().join("output");
        std::fs::create_dir_all(output.join("assets")).unwrap();
        std::fs::create_dir_all(output.join("dir")).unwrap();
        std::fs::write(output.join("index.html"), "<h1>site</h1>").unwrap();
        std::fs::write(output.join("style.css"), "body{}").unwrap();
        std::fs::write(output.join("assets/app.js"), "console.log(1)").unwrap();
        std::fs::write(output.join("dir/index.html"), "<h1>dir</h1>").unwrap();
        std::fs::write(output.join("skipped.html"), "skipped").unwrap();
        std::fs::write(output.join("secret.txt"), "secret").unwrap();

        let run = Run {
            id: "run-site".to_string(),
            prompt: "p".to_string(),
            user_prompt: None,
            model: "m".to_string(),
            priority: 0,
            scheduled_task_id: None,
            status,
            container_id: None,
            exit_code: None,
            error: None,
            workspace_path: temp.path().display().to_string(),
            output_path: output.display().to_string(),
            log_path: temp.path().join("logs.txt").display().to_string(),
            created_at: now(),
            started_at: None,
            finished_at: None,
            session_id: None,
            turn_index: None,
        };

        let artifacts = vec![
            artifact("index.html", false),
            artifact("style.css", false),
            artifact("assets/app.js", false),
            artifact("dir/index.html", false),
            artifact("skipped.html", true),
        ];

        (temp, run, artifacts)
    }

    #[test]
    fn serves_root_with_security_headers() {
        let (_temp, run, artifacts) = fixture(RunStatus::Succeeded);
        let (headers, bytes) = build_site_response(&run, &artifacts, "").unwrap();

        assert_eq!(bytes, b"<h1>site</h1>");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "text/html; charset=utf-8"
        );
        let csp = headers
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("sandbox allow-scripts"));
        assert!(csp.contains("connect-src 'self'"));
        assert_eq!(
            headers
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .unwrap()
                .to_str()
                .unwrap(),
            "*"
        );
        assert_eq!(
            headers
                .get("cross-origin-resource-policy")
                .unwrap()
                .to_str()
                .unwrap(),
            "cross-origin"
        );
        assert_eq!(
            headers
                .get("x-content-type-options")
                .unwrap()
                .to_str()
                .unwrap(),
            "nosniff"
        );
        assert_eq!(
            headers.get("referrer-policy").unwrap().to_str().unwrap(),
            "no-referrer"
        );
        assert_eq!(
            headers.get("cache-control").unwrap().to_str().unwrap(),
            "no-store"
        );
        assert!(headers.get(header::CONTENT_DISPOSITION).is_none());
    }

    #[test]
    fn serves_assets_with_content_types() {
        let (_temp, run, artifacts) = fixture(RunStatus::Succeeded);

        let (headers, bytes) = build_site_response(&run, &artifacts, "style.css").unwrap();
        assert_eq!(bytes, b"body{}");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "text/css; charset=utf-8"
        );

        let (headers, bytes) = build_site_response(&run, &artifacts, "assets/app.js").unwrap();
        assert_eq!(bytes, b"console.log(1)");
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "text/javascript; charset=utf-8"
        );
    }

    #[test]
    fn serves_directory_index_and_spa_fallback() {
        let (_temp, run, artifacts) = fixture(RunStatus::Succeeded);

        let (_, bytes) = build_site_response(&run, &artifacts, "dir").unwrap();
        assert_eq!(bytes, b"<h1>dir</h1>");

        let (_, bytes) = build_site_response(&run, &artifacts, "some/client/route").unwrap();
        assert_eq!(bytes, b"<h1>site</h1>");
    }

    #[test]
    fn rejects_invalid_and_unlisted_paths() {
        let (_temp, run, artifacts) = fixture(RunStatus::Succeeded);

        for path in [
            "../secret.txt",
            "..\\secret.txt",
            "/etc/passwd",
            "dir/../secret.txt",
            "secret.txt",
            "skipped.html",
            "missing.js",
        ] {
            assert!(
                matches!(
                    build_site_response(&run, &artifacts, path),
                    Err(AppError::NotFound(_))
                ),
                "expected not-found for {path}"
            );
        }
    }

    #[test]
    fn rejects_active_runs_and_missing_entries() {
        let (_temp, active, artifacts) = fixture(RunStatus::Running);
        assert!(matches!(
            build_site_response(&active, &artifacts, ""),
            Err(AppError::Conflict(_))
        ));

        let (_temp, finished, _) = fixture(RunStatus::Succeeded);
        assert!(matches!(
            build_site_response(&finished, &[], ""),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn content_types_cover_special_cases() {
        assert_eq!(site_content_type("x.html"), "text/html; charset=utf-8");
        assert_eq!(site_content_type("x.mjs"), "text/javascript; charset=utf-8");
        assert_eq!(site_content_type("x.wasm"), "application/wasm");
        assert_eq!(site_content_type("x.svg"), "image/svg+xml");
        assert_eq!(site_content_type("x.unknown"), "application/octet-stream");
    }

    #[test]
    fn serves_the_rich_site_fixture() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .join("scripts")
            .join("site-fixture");
        let temp = TempDir::new().unwrap();
        let output = temp.path().join("output");
        std::fs::create_dir_all(&output).unwrap();

        for name in ["index.html", "style.css", "app.js", "pixel.svg"] {
            std::fs::copy(source.join(name), output.join(name)).unwrap();
        }

        let run = Run {
            id: "run-fixture".to_string(),
            prompt: "fixture".to_string(),
            user_prompt: None,
            model: "m".to_string(),
            priority: 0,
            scheduled_task_id: None,
            status: RunStatus::Succeeded,
            container_id: None,
            exit_code: Some(0),
            error: None,
            workspace_path: temp.path().display().to_string(),
            output_path: output.display().to_string(),
            log_path: temp.path().join("logs.txt").display().to_string(),
            created_at: now(),
            started_at: None,
            finished_at: None,
            session_id: None,
            turn_index: None,
        };
        let artifacts = ["index.html", "style.css", "app.js", "pixel.svg"]
            .into_iter()
            .map(|path| artifact(path, false))
            .collect::<Vec<_>>();

        let (_, html) = build_site_response(&run, &artifacts, "").unwrap();
        let html = String::from_utf8(html).unwrap();
        assert!(html.contains("<math"));
        assert!(html.contains("<canvas"));
        assert!(html.contains("pixel.svg"));

        let (headers, _) = build_site_response(&run, &artifacts, "style.css").unwrap();
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "text/css; charset=utf-8"
        );

        let (headers, _) = build_site_response(&run, &artifacts, "app.js").unwrap();
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "text/javascript; charset=utf-8"
        );

        let (headers, _) = build_site_response(&run, &artifacts, "pixel.svg").unwrap();
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap().to_str().unwrap(),
            "image/svg+xml"
        );
    }

    async fn test_app(temp: &TempDir) -> (axum::Router, AppState) {
        test_app_with_auth(temp, None).await
    }

    async fn test_app_with_auth(
        temp: &TempDir,
        auth: Option<Arc<BasicAuth>>,
    ) -> (axum::Router, AppState) {
        let mut config = crate::config::Config::from_env().unwrap();
        config.data_dir = temp.path().to_path_buf();
        config.static_dir = temp.path().join("dist");
        config.max_concurrent_runs = 2;
        config.max_parallelism_ceiling = 16;

        let pool = crate::db::test_pool().await;
        let docker: Arc<dyn crate::services::docker::DockerEngine> = Arc::new(FakeDocker::new());
        let secret = Arc::new(SecretBox::from_key([7u8; 32]));
        let provider = Arc::new(ProviderService::new(pool.clone(), secret.clone()));
        provider
            .upsert(crate::models::ProviderUpdateInput {
                base_url: "https://provider.test/v1".into(),
                model: "test-model".into(),
                api_key: Some("test-key".into()),
            })
            .await
            .unwrap();
        let config = Arc::new(config);
        let telegram = TelegramService::new(pool.clone(), secret.clone());
        let skills = Arc::new(SkillService::new(config.clone(), pool.clone(), secret));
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
        let state = AppState {
            config,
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
        (router(state.clone()), state)
    }

    #[tokio::test]
    async fn queue_routes_report_control_and_validate_settings() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let queue = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/queue")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(queue.status(), StatusCode::OK);
        let body = queue.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["paused"], false);
        assert_eq!(value["maxParallelism"], 2);
        assert_eq!(value["queued"].as_array().unwrap().len(), 0);

        let updated = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/queue/settings")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"maxParallelism":4}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated.status(), StatusCode::OK);
        let body = updated.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["maxParallelism"], 4);

        let invalid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/queue/settings")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"maxParallelism":17}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

        let paused = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/queue/pause")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(paused.status(), StatusCode::OK);
        let body = paused.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["paused"], true);

        let resumed = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/queue/resume")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resumed.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn skill_routes_list_and_configure_secrets() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/skills")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);
        let body = list.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let firecrawl = value
            .as_array()
            .unwrap()
            .iter()
            .find(|skill| skill["name"] == "firecrawl")
            .expect("firecrawl skill");
        assert_eq!(firecrawl["configured"], true);
        assert_eq!(firecrawl["secrets"][0]["name"], "FIRECRAWL_API_KEY");
        assert_eq!(firecrawl["secrets"][0]["required"], false);
        assert_eq!(firecrawl["secrets"][0]["configured"], false);

        let saved = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/skills/firecrawl/secrets")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"secrets":{"FIRECRAWL_API_KEY":"fc-1234567890"}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);
        let body = saved.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["configured"], true);
        assert_eq!(value["secrets"][0]["hint"], "fc-1…7890");
        assert!(!String::from_utf8_lossy(&body).contains("fc-1234567890"));

        let toggled_off = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/skills/firecrawl/secrets")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"useKey":false}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(toggled_off.status(), StatusCode::OK);
        let body = toggled_off.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["configured"], true);
        assert_eq!(value["useKey"], false);
        assert_eq!(value["secrets"][0]["configured"], true);
        assert_eq!(value["secrets"][0]["enabled"], false);
        assert_eq!(value["secrets"][0]["hint"], "fc-1…7890");

        let toggled_on = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/skills/firecrawl/secrets")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"useKey":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(toggled_on.status(), StatusCode::OK);
        let body = toggled_on.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["useKey"], true);
        assert_eq!(value["secrets"][0]["enabled"], true);

        let unknown = app
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/skills/missing/secrets")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"secrets":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn session_creation_accepts_and_validates_skills() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"title":"With skills","skills":["firecrawl"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = created.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["skills"][0], "firecrawl");

        let unknown = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"skills":["not-a-skill"]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn session_files_round_trip() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"skills":[]}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = created.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let session_id = value["id"].as_str().unwrap().to_string();

        // Larger than the global 1 MB body limit to prove the upload route limit applies.
        let payload = vec![b'x'; 2 * 1024 * 1024];
        let upload = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/files?name=notes.txt"))
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload.status(), StatusCode::CREATED);
        let body = upload.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["name"], "notes.txt");
        assert_eq!(value["sizeBytes"], payload.len());

        let duplicate = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/files?name=notes.txt"))
                    .body(Body::from("second"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(duplicate.status(), StatusCode::CREATED);
        let body = duplicate.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["name"], "notes (1).txt");

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}/files"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);
        let body = list.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["items"].as_array().unwrap().len(), 2);

        let download = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}/files/notes.txt"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(download.status(), StatusCode::OK);
        assert_eq!(
            download.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/plain"
        );
        let body = download.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.len(), payload.len());

        for path in [
            format!("/api/sessions/{session_id}/files?name=..%2Fevil.txt"),
            format!("/api/sessions/{session_id}/files?name=CON.txt"),
        ] {
            let rejected = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(path)
                        .body(Body::from("nope"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
        }

        let empty = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/files?name=empty.txt"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

        let deleted = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/sessions/{session_id}/files/notes.txt"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let missing = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}/files/notes.txt"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn schedules_crud_and_run_now() {
        let temp = TempDir::new().unwrap();
        let (app, state) = test_app(&temp).await;
        state.orchestrator.set_paused(true).await.unwrap();

        let invalid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/schedules")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Bad","prompt":"Do it","scheduleKind":"interval","intervalMinutes":60,"telegramMode":"important"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/schedules")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Daily report","prompt":"Update the report.","skills":["firecrawl"],"scheduleKind":"interval","intervalMinutes":60,"telegramMode":"off"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = created.into_body().collect().await.unwrap().to_bytes();
        let schedule: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let schedule_id = schedule["id"].as_str().unwrap().to_string();
        assert_eq!(schedule["enabled"], true);
        assert!(schedule["nextRunAt"].is_string());

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/schedules")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = list.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["items"].as_array().unwrap().len(), 1);

        let run = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/schedules/{schedule_id}/run"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(run.status(), StatusCode::CREATED);
        let body = run.into_body().collect().await.unwrap().to_bytes();
        let run: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(run["scheduledTaskId"], schedule_id.as_str());
        let session_id = run["sessionId"].as_str().unwrap().to_string();

        let session = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = session.into_body().collect().await.unwrap().to_bytes();
        let session: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(session["origin"], "scheduled");
        assert_eq!(session["title"], "Daily report");

        let sessions = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sessions")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = sessions.into_body().collect().await.unwrap().to_bytes();
        let sessions: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(sessions["items"].as_array().unwrap().len(), 0);

        let updated = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/schedules/{schedule_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Hourly report","prompt":"Update the report again.","skills":[],"scheduleKind":"daily","atTime":"09:30","telegramMode":"off"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated.status(), StatusCode::OK);
        let body = updated.into_body().collect().await.unwrap().to_bytes();
        let updated: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(updated["scheduleKind"], "daily");
        assert_eq!(updated["atTime"], "09:30");

        let deleted = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/schedules/{schedule_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let session = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = session.into_body().collect().await.unwrap().to_bytes();
        let session: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(session["origin"], "user");
    }

    #[tokio::test]
    async fn telegram_settings_are_encrypted_and_preserved() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let initial = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/settings/telegram")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = initial.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["configured"], false);

        let saved = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/settings/telegram")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"botToken":"123456:test-token","chatId":"42"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(saved.status(), StatusCode::OK);
        let body = saved.into_body().collect().await.unwrap().to_bytes();
        let raw = String::from_utf8_lossy(&body);
        assert!(!raw.contains("test-token"));
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["configured"], true);
        assert_eq!(value["chatId"], "42");

        let preserved = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/settings/telegram")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"chatId":"99"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = preserved.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["configured"], true);
        assert_eq!(value["chatId"], "99");
    }

    #[tokio::test]
    async fn tasks_crud_and_first_turn_composition() {
        let temp = TempDir::new().unwrap();
        let (app, state) = test_app(&temp).await;
        state.orchestrator.set_paused(true).await.unwrap();

        let invalid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/tasks")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Bad","instructions":"Do it","skills":["missing"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/tasks")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Tender analysis","description":"Summarize a tender","instructions":"Analyze the tender below and summarize it.","skills":["firecrawl"]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let body = created.into_body().collect().await.unwrap().to_bytes();
        let task: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let task_id = task["id"].as_str().unwrap().to_string();
        assert_eq!(task["skills"][0], "firecrawl");

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/tasks")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = list.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["items"].as_array().unwrap().len(), 1);

        let session = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from(format!(r#"{{"taskId":"{task_id}"}}"#)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(session.status(), StatusCode::CREATED);
        let body = session.into_body().collect().await.unwrap().to_bytes();
        let session: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let session_id = session["id"].as_str().unwrap().to_string();
        assert_eq!(session["taskId"], task_id.as_str());
        assert_eq!(session["taskName"], "Tender analysis");
        assert_eq!(session["skills"][0], "firecrawl");

        let turn = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/turns"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"Tender 42 details"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(turn.status(), StatusCode::CREATED);
        let body = turn.into_body().collect().await.unwrap().to_bytes();
        let run: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            run["prompt"],
            "Analyze the tender below and summarize it.\n\nTender 42 details"
        );
        assert_eq!(run["userPrompt"], "Tender 42 details");

        let updated = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/tasks/{task_id}"))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"Tender review","instructions":"Review the tender.","skills":[]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(updated.status(), StatusCode::OK);

        let detail = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/sessions/{session_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = detail.into_body().collect().await.unwrap().to_bytes();
        let detail: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(detail["taskName"], "Tender analysis");

        let deleted = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/tasks/{task_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT);

        let missing = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/tasks/{task_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn standalone_run_creation_is_not_exposed() {
        let temp = TempDir::new().unwrap();
        let (app, _state) = test_app(&temp).await;

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/runs")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"do work"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    #[tokio::test]
    async fn session_turn_rejects_a_busy_session() {
        let temp = TempDir::new().unwrap();
        let (app, state) = test_app(&temp).await;
        state.orchestrator.set_paused(true).await.unwrap();

        let create = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = create.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let session_id = value["id"].as_str().unwrap().to_string();

        let first = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/turns"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"first"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::CREATED);
        let body = first.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["queuePosition"], 1);

        let second = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/sessions/{session_id}/turns"))
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"prompt":"second"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(second.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn basic_auth_protects_all_routes_when_enabled() {
        let temp = TempDir::new().unwrap();
        let auth = Arc::new(BasicAuth::new("admin", "correct horse battery staple"));
        let (app, _state) = test_app_with_auth(&temp, Some(auth)).await;

        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
        assert!(unauthorized
            .headers()
            .get("www-authenticate")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("Basic "));

        let preflight = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(preflight.status(), StatusCode::UNAUTHORIZED);

        let credentials =
            base64::engine::general_purpose::STANDARD.encode("admin:correct horse battery staple");
        let authorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("authorization", format!("Basic {credentials}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authorized.status(), StatusCode::OK);

        let wrong = base64::engine::general_purpose::STANDARD.encode("admin:wrong");
        let rejected = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("authorization", format!("Basic {wrong}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rejected.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn session_routes_create_list_and_delete() {
        let temp = TempDir::new().unwrap();
        let mut config = crate::config::Config::from_env().unwrap();
        config.data_dir = temp.path().to_path_buf();
        config.static_dir = temp.path().join("dist");

        let pool = crate::db::test_pool().await;
        let docker: Arc<dyn crate::services::docker::DockerEngine> = Arc::new(FakeDocker::new());
        let secret = Arc::new(SecretBox::from_key([7u8; 32]));
        let provider = Arc::new(ProviderService::new(pool.clone(), secret.clone()));
        let config = Arc::new(config);
        let telegram = TelegramService::new(pool.clone(), secret.clone());
        let skills = Arc::new(SkillService::new(config.clone(), pool.clone(), secret));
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
        let state = AppState {
            config,
            pool,
            docker,
            provider,
            orchestrator,
            sessions,
            skills,
            tasks,
            telegram,
            schedules,
            auth: None,
        };
        let app = router(state);

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/sessions")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let session_id = value["id"].as_str().unwrap().to_string();

        let list = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/sessions")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list.status(), StatusCode::OK);

        let delete = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/sessions/{session_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete.status(), StatusCode::NO_CONTENT);
    }
}
