## Context

`agent-homebase` is greenfield: the repository currently contains only OpenSpec scaffolding and agent command definitions. This change establishes the first working product: a local, single-operator web console that launches agent runs, each in its own Docker container, against a user-configured TrustedTokens (OpenAI-compatible) endpoint.

The agentic loop is not being written from scratch. `@playspawn-games/agent-runtime-base@0.1.0` provides a headless NestJS runtime with an OpenCode-compatible HTTP contract, a tool-enabled loop, and a configurable model provider. The reference implementation at `../gametok/agent-runtime` shows how to consume it (`AgentRuntimeModule.forRoot`, `bootstrapAgentRuntime`, OpenAI-compatible provider env vars, extra options/config). That reference is game-specific and multi-service; this design keeps only the generic pieces.

Constraints carried from the proposal and environment:

- Three subprojects in one repository: Rust backend, React frontend, TypeScript runtime harness.
- One Docker container per run, executed on the local host (Docker Desktop on Windows dev machines; Linux hosts in general).
- SQLite is the only datastore. Run state is intentionally minimal in v1 and will grow.
- The private package must be fetched from GitHub Packages; the token must never be committed or baked into an image.
- The TrustedTokens endpoint is user-configurable. The expected default (shown as the UI placeholder) is `https://api.trustedtokens.eu/v1`; whether `/v1` belongs in the base URL will be confirmed against the live API rather than hard-coded.
- No integrations (MCP, skills, web fetch) in v1. The agent's only required action is writing a response into a captured output directory.
- Single user, local trust boundary: the UI has no authentication in v1 and binds to loopback.

## Goals / Non-Goals

**Goals:**

- Configure and test a TrustedTokens OpenAI-compatible connection from the frontend.
- Create a run from a prompt, execute it in an isolated container, and observe it through the UI.
- Persist run state, configuration snapshots, and captured artifacts in SQLite + a run directory.
- Capture the agent's primary response plus any files it writes under `output/`, and expose them for viewing/download.
- Make the runtime image reproducible from the private registry and runnable without manual container commands.
- Cancel a run and recover cleanly after backend restarts.

**Non-Goals:**

- Multi-user accounts, login, per-user isolation, or remote (non-loopback) exposure.
- Multi-turn conversations, resuming a session from the UI, or streaming tokens (polling only in v1).
- Agent integrations/tools beyond the built-in filesystem/shell toolset, MCP servers, or skills.
- Scheduling, queues across hosts, Kubernetes, or horizontal scaling.
- Fine-grained artifact retention/GC policies; manual deletion is enough for v1.
- Building the runtime image at run time (images are prebuilt).

## Decisions

### 1. Repository shape: three buildable subprojects, one deployable backend

```
agent-homebase/
  backend/     Rust: HTTP API, orchestration, SQLite, Docker control
  frontend/    React + Vite + TypeScript SPA
  runtime/     NestJS + agent-runtime-base harness; owns its Dockerfile
  data/        gitignored: homebase.db, secret.key, runs/<id>/...
  openspec/
```

The Rust backend is the only long-running service in production and serves the built SPA from `frontend/dist` when present. The runtime is not a service: it is invoked as a one-shot container process.

Alternatives considered:
- **Single Rust process embedding Node**: fragile FFI/process embedding, no container isolation.
- **Node/NestJS backend**: would share a language with the harness but loses Rust's typed Docker/DB ecosystem and the user's stated stack choice.
- **Separate backend per subproject**: unnecessary operational surface for a local tool.

### 2. Runtime invocation: one-shot in-process loop, files as the contract

The harness has two modes:

- `run` (container entrypoint): build a Nest application context from `AgentRuntimeModule.forRoot({})`, resolve `SessionService`, create a session with `directory=/workspace`, send the prompt, then write results and exit.
- `serve` (developer aid): the documented `bootstrapAgentRuntime` HTTP surface, used for manual debugging and future streaming work.

In `run` mode the harness:

1. Reads `/workspace/.homebase/input.json` (`prompt`, `model`, `runId`, limits).
2. Creates the session and calls `sendMessage` with the prompt and requested model.
3. Ensures `/workspace/output/` exists and writes atomically (temp file + rename):
   - `response.md` — the agent's final text **unless the agent already wrote this file itself** (agent-authored content wins).
   - `result.json` — status, model, timings, token usage, error, harness version.
   - `transcript.json` — lossless session state export for later inspection.
   - `trace.json` — per-call/per-tool trace, when available.
4. Exits `0` on a completed run, non-zero on failure (with the error also in `result.json`).

The prompt instructs the agent to write its answer to `/workspace/output/response.md`; the harness's final-message fallback guarantees a response even if the agent only replies in chat.

Alternatives considered:
- **Backend drives the HTTP API** (start container, wait for port, `POST /session`, `POST /session/:id/message`): closer to the reference and natural for streaming, but adds port allocation, readiness polling, per-run HTTP auth, and a second failure surface for v1. Kept as `serve` mode for later.
- **Backend passes the prompt via env**: risks size limits and exposure in process listings. A mounted file is durable and inspectable.

### 3. Filesystem contract

One read-write bind mount per run:

| Host path | Container path | Purpose |
| --- | --- | --- |
| `data/runs/<run-id>/workspace` | `/workspace` | Agent working directory; `.homebase/input.json` and `output/` live here |
| `data/runs/<run-id>/logs.txt` | — | Backend-written Docker log stream (host only) |

Output is nested under the workspace so the runtime's own path restrictions (workspace-scoped tools) cannot block writes. The backend captures **only** `workspace/output/`, computes a file manifest (relative path, size, SHA-256), and serves it.

Path handling: canonicalize on capture, reject symlinks escaping the output root, and reject `..` in download paths.

### 4. Backend architecture (Rust)

Crates: `axum` (HTTP), `tokio` (async runtime), `sqlx` + SQLite (queries/migrations), `bollard` (Docker API), `reqwest` (provider test), `serde`, `tracing`, `tower-http` (CORS + static files), `aes-gcm` (secret at rest), `uuid`, `thiserror`/`anyhow`.

```
HTTP handlers ──► RunService ──► Orchestrator (tokio tasks + Semaphore)
                     │                 │
                     ▼                 ▼
                 SQLite (sqlx)     DockerEngine trait ──► bollard
                     ▲                 │
                     └──── run events ─┘
```

- **`RunService`** owns state transitions and validation; every transition writes a `run_events` row.
- **`Orchestrator`** runs one task per attempt: prepare dirs → acquire semaphore slot → ensure image exists → create/start container → stream logs → wait → capture output → finalize.
- **`DockerEngine` trait** wraps the subset used (`inspect_image`, `create_container`, `start`, `stop`, `kill`, `logs`, `wait`, `remove`, `list_containers`), so orchestration tests use a fake.
- **Reconciliation on boot**: list containers with label `homebase.managed=true`; runs still marked active adopt a live container or are marked `failed` with `interrupted by backend restart`.
- **Concurrency**: `HOMEBASE_MAX_CONCURRENT_RUNS` (default 2) via a semaphore; queued runs stay `queued`.

Container settings:

- Image: `homebase/agent-runtime:0.1.0` (configurable `HOMEBASE_RUNTIME_IMAGE`).
- Labels: `homebase.managed=true`, `homebase.run_id=<id>`.
- Env: `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `AGENT_PROVIDER_ID=openai-compatible`, `AGENT_MODEL`, `AGENT_PREWARM=false`, `AGENT_ATTEMPT_TIMEOUT_MS`, `HOMEBASE_INPUT_PATH`, `HOME=/tmp`, `NODE_ENV=production`.
- No published ports, non-root user, `no-new-privileges`, memory/CPU/PID limits, read-only root filesystem with `tmpfs /tmp` (fallback to writable root if the runtime requires it), bridge network for outbound access to TrustedTokens only.
- Stop policy: 10s graceful stop on cancel, then kill; removal after a configurable retention window (default: keep container metadata removed, run files kept).

### 5. Persistence model (SQLite)

`sqlx` migrations; WAL mode and `busy_timeout` enabled.

```
provider_settings(
  id INTEGER PRIMARY KEY CHECK (id = 1),
  base_url TEXT NOT NULL,
  model TEXT NOT NULL,
  api_key_ciphertext BLOB NOT NULL,
  api_key_nonce BLOB NOT NULL,
  updated_at TEXT NOT NULL
)

runs(
  id TEXT PRIMARY KEY,
  prompt TEXT NOT NULL,
  model TEXT NOT NULL,
  status TEXT NOT NULL,           -- queued|preparing|starting|running|cancelling|
                                  -- succeeded|failed|cancelled
  container_id TEXT,
  exit_code INTEGER,
  error TEXT,
  workspace_path TEXT NOT NULL,
  output_path TEXT NOT NULL,
  log_path TEXT NOT NULL,
  created_at TEXT NOT NULL,
  started_at TEXT,
  finished_at TEXT
)

run_events(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,             -- status|log|error
  message TEXT NOT NULL,
  created_at TEXT NOT NULL
)

run_artifacts(
  run_id TEXT NOT NULL REFERENCES runs(id) ON DELETE CASCADE,
  relative_path TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  PRIMARY KEY (run_id, relative_path)
)
```

The provider's API key is encrypted with AES-256-GCM. The key comes from `HOMEBASE_SECRET_KEY` (base64, 32 bytes) or is generated once into `data/secret.key` with owner-only permissions. The API never returns the key — only `hasApiKey`, a masked hint, and `updatedAt`.

`provider_settings.base_url` is stored verbatim (the user may include or omit `/v1`); the backend trims a trailing slash before joining `/chat/completions` for the connection test. The frontend defaults the field to `https://api.trustedtokens.eu/v1` but always lets the user override it.

Provider selection is a single row in v1 (`id = 1`), matching the single-operator scope; the table shape leaves room for profiles later.

### 6. HTTP API (backend)

Base: `/api`, JSON, loopback by default.

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/health` | liveness + Docker daemon/image availability |
| `GET` | `/settings/provider` | masked provider settings |
| `PUT` | `/settings/provider` | set base URL, model, optional new API key |
| `POST` | `/settings/provider/test` | one tiny chat completion; returns ok/latency/error |
| `GET` | `/runs` | list with status filter + pagination |
| `POST` | `/runs` | create run `{ prompt, model? }` |
| `GET` | `/runs/:id` | run + events + artifact manifest |
| `POST` | `/runs/:id/cancel` | request cancellation |
| `GET` | `/runs/:id/logs` | captured container logs (text/plain) |
| `GET` | `/runs/:id/artifacts` | manifest |
| `GET` | `/runs/:id/artifacts/*path` | raw file download, traversal-guarded |
| `DELETE` | `/runs/:id` | delete a terminal run and its files |

No SSE/WebSocket in v1. The frontend polls `GET /runs` / `GET /runs/:id` (1s while active, 5s otherwise). CORS allows `http://localhost:5173` in dev only.

### 7. Frontend

React 19 + Vite + TypeScript, React Router, TanStack Query, Tailwind CSS. Three screens:

- **Runs**: list with status badges, new-run composer (prompt + model override), empty state that links to settings.
- **Run detail**: timeline from `run_events`, live-ish status, prompt, rendered `response.md` (Markdown), artifact list/downloads, logs, cancel button.
- **Settings**: base URL, model, write-only API key field, “Test connection” with result feedback, explanation of where the key is stored.

Dev: Vite proxies `/api` to `http://127.0.0.1:8080`. Production: backend serves `frontend/dist` with SPA fallback. No global state library; server state lives in Query cache.

### 8. Private registry access

- `runtime/.npmrc` (committed) contains only scope routing and an env placeholder:
  `@playspawn-games:registry=https://npm.pkg.github.com`, `//npm.pkg.github.com/:_authToken=${NODE_AUTH_TOKEN}`. (No global `always-auth`: it can leak the token to npmjs.org.)
- Local installs use a **personal access token (classic)** with the `read:packages` scope in the developer's environment (`NODE_AUTH_TOKEN`) or user-level `~/.npmrc`; the project never stores it. GitHub Packages documents classic PATs as the supported token type for npm.
- If the organization enforces SAML SSO, the token must be explicitly authorized for `playspawn-games` before it can read the package.
- If the organization blocks classic PATs (or returns the “forbids access via a personal access token (classic)” error), fall back to a fine-grained PAT scoped to the `gametok` repository with `Packages: Read`; if that is rejected, a GitHub App installation token is the remaining option. The setup steps in the tasks artifact will cover the classic path and the fallback.
- Image builds use a **token-only** BuildKit secret, never `ARG`/`ENV`:
  `RUN --mount=type=secret,id=npm_token NODE_AUTH_TOKEN="$(cat /run/secrets/npm_token)" npm ci`.
  The build command supplies `--secret id=npm_token,src=<file containing the token>`; the project `.npmrc` expands `${NODE_AUTH_TOKEN}`, so the token is never written into an image layer or a config file inside the build.
- `package-lock.json` pins `@playspawn-games/agent-runtime-base` to `0.1.0` and records the resolved GitHub Packages URL.
- If the user's token lacks org SSO authorization, `npm ci` fails with 403/404; the error surfaces in the image build, not at run time.

### 9. Runtime image

Multi-stage build in `runtime/Dockerfile`:

1. `node:22-bookworm-slim` builder: install `npm` deps with the BuildKit secret, `npm run build`.
2. Prune dev dependencies; copy `dist`, `node_modules`, `package.json` into a slim runtime stage.
3. Create unprivileged user `agent` (UID 10001), `WORKDIR /workspace`, `USER agent`, entrypoint `node dist/main.js run`.

`sharp` (a transitive dependency) needs glibc, hence Debian slim rather than Alpine. No git/curl/browser tooling is installed in v1, keeping the image small and the agent's capability surface minimal.

### 10. Status machine and cancellation

```
queued → preparing → starting → running → succeeded
   │         │          │          ├──→ failed
   │         │          │          └──→ cancelling → cancelled
   └─────────┴──────────┴──→ failed (setup error, start error, timeout)
```

Cancellation is cooperative at the HTTP layer and forceful at the container layer: set `cancelling`, `stop` (10s), `kill` if needed, capture whatever exists, then finalize `cancelled`. A run whose container exits non-zero for any reason is `failed` with the last log lines as the error hint.

## Risks / Trade-offs

- **Docker socket access is root-equivalent** → Bind the backend to 127.0.0.1, treat the host as trusted, never expose the API remotely; document the risk. Container hardening (non-root, no-new-privileges, read-only root, limits) reduces but does not eliminate risk.
- **Registry token leakage** → Scope token to `read:packages`, pass only via BuildKit secret, keep `.npmrc` token-free, `.gitignore` npm debug logs and any `.env`.
- **Windows bind-mount quirks (Docker Desktop/WSL2)** → Normalize to absolute paths, use forward slashes when constructing mounts, and verify container write access in a smoke test; fall back to a named volume + copy-out if bind permissions fail.
- **Agent produces no output** → Prompt explicitly requires `output/response.md`; harness falls back to the final assistant message; missing output still yields a `failed` run with logs.
- **Non-deterministic or runaway runs** → Backend wall-clock cap (default 15 min) plus the runtime's own `AGENT_ATTEMPT_TIMEOUT_MS`; force-kill after grace.
- **SQLite write contention** → WAL + `busy_timeout`; orchestration writes are short and serialized per run. Single-process backend avoids multi-writer complexity.
- **Image build requires private registry access during setup** → Provide a documented preflight (`npm view`/`docker build`) and a clear health error when the image is absent; CI uses a repository secret.
- **Secrets at rest are only as strong as the local key file** → Owner-only ACLs, key override via env for CI, never log decrypted values; acceptable for a local single-user tool.
- **No auth on the UI/API** → Loopback binding and documented “do not expose” constraint; real auth is deferred.
- **Base package API drift** → Pin `0.1.0` exactly, wrap it behind the harness's `run` entrypoint, and keep the backend contract file-based so a runtime upgrade does not change the backend.

## Migration Plan

Greenfield; no data migration.

1. Bootstrap the three subprojects and the private registry configuration.
2. Build and tag the runtime image (`homebase/agent-runtime:0.1.0`).
3. Start the backend; it creates `data/`, runs SQLite migrations, and serves the SPA.
4. Configure the TrustedTokens provider in the UI and run the connection test.
5. Create a run and confirm output capture.

Rollback: stop the backend, remove containers labeled `homebase.managed=true`, and delete `data/` to discard all state. No external systems are mutated.

## Open Questions

- Does the `playspawn-games` organization enforce SAML SSO or block classic PATs? The recommended token is a classic PAT with `read:packages`; an SSO authorization or fine-grained fallback may be required.
- Is `@playspawn-games/agent-runtime-base@0.1.0` actually published to GitHub Packages, or only linked via `file:../agent-runtime-base` in `gametok`? A `404` after authentication means it must be published first.
- Which TrustedTokens model IDs should be offered in the UI, and does the API require anything beyond `Authorization: Bearer <key>`?
- Is Node 22 the intended runtime baseline for `agent-runtime-base@0.1.0`?
- Default concurrency: is 2 simultaneous containers acceptable on the target machine, or should v1 serialize runs?
- Artifact retention: should runs be deletable only manually, or is an automatic age/size cap wanted before v2?
- Should the backend serve the SPA in development too, or is the Vite dev server with proxy the expected workflow?
