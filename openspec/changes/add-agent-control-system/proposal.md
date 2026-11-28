## Why

Running agents currently requires driving a harness by hand, with no durable record of what ran, which model it used, or what it produced. We need a local, web-based control system where a user can configure a TrustedTokens connection, launch agents as isolated Docker containers, and collect their output — without adopting a hosted orchestration platform. This first version establishes the control plane and the run/output loop; richer state and integrations come later.

## What Changes

- Introduce three subprojects in this repository:
  - **Rust backend**: HTTP API, run orchestration, Docker container lifecycle, SQLite persistence.
  - **React frontend**: configure the TrustedTokens connection and manage/inspect agent runs.
  - **Agent runtime harness**: a headless TypeScript service built on `@playspawn-games/agent-runtime-base@0.1.0`, packaged as a container image and driven by the backend.
- Add private GitHub npm registry access for the `@playspawn-games` scope (project `.npmrc` + token supplied at install/build time, never committed).
- Persist runs, their configuration, status, and captured output metadata in SQLite.
- Execute exactly one Docker container per agent run on the local host, with a per-run workspace and output directory mounted into the container.
- Capture the agent's written response from the output directory and make it retrievable through the API and UI.
- Let the user configure and test an OpenAI-compatible TrustedTokens endpoint (base URL, API key, model) from the frontend; the backend injects it into the run container.
- Explicitly out of scope for v1: integrations/tools, multi-host scheduling, streaming token output, multi-tenant auth, and rich conversation state.

## Capabilities

### New Capabilities

- `agent-runs`: Create, list, inspect, and cancel agent runs; define and persist run lifecycle states and per-run configuration snapshots.
- `container-execution`: Launch one Docker container per run on the host, with a per-run workspace/output mount, resource limits, and reliable start/stop/cleanup behavior.
- `run-output-capture`: Define the output-directory contract the agent writes to, capture produced files after completion, and expose the primary response and artifacts to the user.
- `provider-configuration`: Manage the TrustedTokens OpenAI-compatible connection (base URL, API key, model selection), including validation/testing and safe handling of the API key at rest and in transit to the container.
- `runtime-harness`: Define the headless agent runtime subproject's contract, container image build, and consumption of `@playspawn-games/agent-runtime-base@0.1.0` from the private GitHub npm registry.

### Modified Capabilities

None — no existing specs in this repository.

## Impact

- **New code**: `backend/` (Rust), `frontend/` (React/TypeScript), and `runtime/` (TypeScript harness) subprojects, plus Docker build assets and SQLite migrations.
- **New dependencies**: Rust web/async/DB/Docker crates (e.g. axum or actix-web, tokio, sqlx or rusqlite, bollard); React tooling; the private `@playspawn-games/agent-runtime-base` package and its transitive AI SDK dependencies.
- **External systems**: local Docker daemon (socket access), TrustedTokens OpenAI-compatible API, GitHub Packages (npm.pkg.github.com) with a read token.
- **Security**: provider API keys must be encrypted/persisted safely, never logged, and passed to containers without baking them into images; registry tokens must stay out of the repo and image layers.
- **Reference**: follows patterns from `../gametok/agent-runtime` (NestJS harness, OpenAI-compatible provider wiring), simplified to a headless single-response run.
