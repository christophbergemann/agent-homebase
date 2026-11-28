## 1. Foundation and project scaffolding

- [x] 1.1 Create `backend/`, `frontend/`, `runtime/`, and `scripts/` directories with a root README skeleton.
- [x] 1.2 Add a root `.gitignore` covering `data/`, `target/`, `node_modules/`, `dist/`, `*.log`, `.env`, and token/image scratch files.
- [x] 1.3 Initialise the Rust crate in `backend/` with the axum/tokio/sqlx/bollard/reqwest dependency set and a minimal server entrypoint.
- [x] 1.4 Initialise the React/Vite/TypeScript app in `frontend/` with Tailwind, React Router, TanStack Query, and an `/api` dev proxy to `127.0.0.1:8080`.
- [x] 1.5 Add root task scripts (`scripts/install.ps1`, `build.ps1`, `test.ps1`, `dev.ps1` or a justfile) and document prerequisites (Rust, Node 22, Docker Desktop with BuildKit).
- [x] 1.6 Verify `cargo run`, `npm run dev`, and the placeholder backend endpoint start cleanly.

## 2. Private registry and runtime dependencies

- [x] 2.1 Create `runtime/.npmrc` with `@playspawn-games:registry=https://npm.pkg.github.com` and `//npm.pkg.github.com/:_authToken=${NODE_AUTH_TOKEN}`; confirm no token literal is present.
- [x] 2.2 Create `runtime/package.json` with the NestJS/AI SDK dependencies and `@playspawn-games/agent-runtime-base` pinned to `0.1.0`.
- [x] 2.3 Run `npm install` with `NODE_AUTH_TOKEN`, commit `package-lock.json`, and verify the resolved version and registry URL.
- [x] 2.4 Confirm `@playspawn-games/agent-runtime-base@0.1.0` is published and readable; if not, publish it from `../gametok/agent-runtime-base` with a `write:packages` token or obtain the tarball.
- [x] 2.5 Document token creation (classic PAT with `read:packages`, SSO authorization, fine-grained fallback) and the `npm view` verification command.
- [x] 2.6 Add `runtime/.dockerignore` excluding `node_modules`, `dist`, tests, and any token files.

## 3. Backend foundation

- [x] 3.1 Add configuration loading with env defaults: bind `127.0.0.1:8080`, data directory, runtime image, concurrency 2, run timeout, capture limits, and log cap.
- [x] 3.2 Add SQLite pool setup with WAL mode, `busy_timeout`, and a migration runner executed at startup.
- [x] 3.3 Add migrations for `provider_settings`, `runs`, `run_events`, and `run_artifacts` matching the design schema.
- [x] 3.4 Implement `RunStatus`, allowed transitions, terminal detection, and unit tests for the state machine.
- [x] 3.5 Implement repositories for runs, run events, provider settings, and artifacts with tests against a temporary SQLite database.
- [x] 3.6 Implement the AES-256-GCM secret box: load `HOMEBASE_SECRET_KEY` or generate `data/secret.key` with owner-only permissions; add round-trip tests.
- [x] 3.7 Add a typed API error model returning JSON errors without secrets, plus request tracing with sensitive-field redaction.
- [x] 3.8 Implement `GET /api/health` including Docker daemon connectivity and runtime image presence.
- [x] 3.9 Build the axum router with application state, dev-only CORS, and SPA static-file fallback.
- [x] 3.10 Add backend tests for repositories, status transitions, secret handling, and health responses.

## 4. Provider configuration (backend)

- [x] 4.1 Implement the provider settings service: single-row upsert, key-preserving updates, URL/model validation, and a masked read model.
- [x] 4.2 Add `GET`/`PUT /api/settings/provider` with masked responses and no key disclosure.
- [x] 4.3 Implement the connection test client (`<base>/chat/completions`, bearer auth, 15s timeout) and `POST /api/settings/provider/test` with sanitized errors.
- [x] 4.4 Add backend tests for validation, key preservation, masking, trailing-slash normalization, and connection-test failures.

## 5. Runtime harness and image

- [x] 5.1 Scaffold the NestJS harness with `AgentRuntimeModule.forRoot({})` and the TypeScript build config.
- [x] 5.2 Implement input parsing from `HOMEBASE_INPUT_PATH` with prompt/model/runId validation and fail-fast errors.
- [x] 5.3 Implement `run` mode: create the application context, resolve `SessionService`, create a workspace session, and send the prompt.
- [x] 5.4 Add the system/prompt instruction requiring `output/response.md`, and disable MCP, skills, webfetch, and prewarm.
- [x] 5.5 Implement atomic writers for `response.md` (agent content wins, final-message fallback), `result.json`, `transcript.json`, and `trace.json`.
- [x] 5.6 Map harness failures to non-zero exit codes and write an error-bearing `result.json` whenever possible.
- [x] 5.7 Handle `SIGTERM` with a best-effort `cancelled` result and a bounded shutdown.
- [x] 5.8 Add a development-only `serve` mode using the base runtime's HTTP bootstrap.
- [x] 5.9 Add harness tests for input validation, fallback response, atomic writes, and failure reporting.
- [x] 5.10 Write `runtime/Dockerfile` as a multi-stage build with a BuildKit `npm_token` secret, non-root user, and the `homebase/agent-runtime:0.1.0` tag.
- [x] 5.11 Add `scripts/build-image.ps1` that supplies `NODE_AUTH_TOKEN` as a build secret and verifies the token is absent from image history and environment.
- [x] 5.12 Add `scripts/mock-openai.mjs`, a minimal OpenAI-compatible chat-completions server for local smoke tests.
- [x] 5.13 Run the image against the mock endpoint and verify exit code, `response.md`, `result.json`, and captured logs.

## 6. Container execution and orchestration

- [x] 6.1 Define the `DockerEngine` trait (inspect image, create/start/wait/stop/kill/remove, logs, list) and a fake implementation for tests.
- [x] 6.2 Implement the bollard-backed engine with `DOCKER_HOST`/platform defaults and connection error reporting.
- [x] 6.3 Implement the container spec builder: labels, workspace mount, provider env, resource limits, non-root, no ports, no-new-privileges, read-only root with `/tmp` tmpfs.
- [x] 6.4 Add image preflight that fails the run with a build-command hint before any container is created.
- [x] 6.5 Implement log streaming to `logs.txt` with the configured cap and a truncation marker.
- [x] 6.6 Implement start/wait/exit-code handling, status mapping, and container removal after terminal states.
- [x] 6.7 Implement wall-clock timeout and cancellation escalation (10s stop, then kill) with correct final statuses.
- [x] 6.8 Implement the orchestrator with the concurrency semaphore, queued scheduling, and per-run task lifecycle.
- [x] 6.9 Implement startup reconciliation: adopt live containers, fail interrupted runs, remove orphaned containers, and resume queued runs.
- [x] 6.10 Add orchestrator tests with the fake engine and one ignored integration test against real Docker.

## 7. Run APIs and output capture

- [x] 7.1 Implement run creation with prompt validation, provider prerequisite, model snapshot, `queued` persistence, and an initial event.
- [x] 7.2 Implement run list/detail endpoints with pagination, status filter, event history, and artifact manifest.
- [x] 7.3 Implement cancel and delete endpoints with state guards and run-directory cleanup.
- [x] 7.4 Implement workspace preparation: create `workspace/` and `workspace/output/`, write `input.json`, and enforce absolute paths.
- [x] 7.5 Implement output capture: recursive scan, regular-file filter, symlink-escape rejection, SHA-256 manifest, and per-file/per-run limits.
- [x] 7.6 Parse `result.json` to reconcile harness status and timings, and detect missing output.
- [x] 7.7 Implement artifact manifest/download and log endpoints with traversal guards and content-type handling.
- [x] 7.8 Wire capture and finalization into the orchestrator, including failed and missing-output outcomes.
- [x] 7.9 Add tests for capture limits, symlink/traversal rejection, digest correctness, and missing-output handling.

## 8. Frontend console

- [x] 8.1 Build the app shell: layout, navigation, and routes for runs, run detail, and settings.
- [x] 8.2 Add a typed API client and TanStack Query hooks with consistent error handling.
- [x] 8.3 Build the provider settings page with the `https://api.trustedtokens.eu/v1` default, write-only key field, save action, and test-connection feedback.
- [x] 8.4 Build the runs list with status badges, filters, polling, and an empty state.
- [x] 8.5 Build the new-run composer with prompt, optional model override, and provider-not-configured guidance.
- [x] 8.6 Build the run detail view: status timeline, prompt, sanitized Markdown response, artifact downloads, logs, and cancel action.
- [x] 8.7 Add polling behavior (1s while active, 5s otherwise) that stops on terminal status.
- [x] 8.8 Add frontend tests for settings, run creation, list states, and detail rendering.
- [x] 8.9 Produce a production build with the API base configured for same-origin serving.

## 9. Integration, hardening, and documentation

- [x] 9.1 Serve `frontend/dist` from the backend with SPA fallback and verify deep links in production mode.
- [x] 9.2 Add an end-to-end smoke script: build the image, start the backend, configure a provider (mock or TrustedTokens), create a run, poll to success, and download the response.
- [x] 9.3 Manually verify on Windows/Docker Desktop: bind-mount writes, cancellation, restart reconciliation, and timeout handling.
- [x] 9.4 Run `cargo fmt --check`, `cargo clippy -- -D warnings`, backend tests, frontend lint/tests/build, and harness tests; fix all failures.
- [x] 9.5 Scan the repository and image for secrets/tokens; confirm loopback-only binding and that `.env`, `data/`, and token scratch files are ignored.
- [x] 9.6 Write setup and troubleshooting docs: token setup, image build, Docker requirements, provider URL, and common failures.
- [x] 9.7 Run `openspec validate add-agent-control-system --strict` and confirm the implementation matches all five capability specs.
