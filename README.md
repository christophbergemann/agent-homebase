# Agent Homebase

A local web console for running agents on this machine. Each run executes in its own
Docker container using a headless runtime built on
`@playspawn-games/agent-runtime-base`, talks to a configurable OpenAI-compatible
provider (default: TrustedTokens), and writes its response into a captured output
directory.

## Subprojects

| Directory | Stack | Role |
| --- | --- | --- |
| `backend/` | Rust (axum, sqlx, bollard) | HTTP API, run orchestration, SQLite, Docker |
| `frontend/` | React + Vite + TypeScript | Web console |
| `runtime/` | NestJS + TypeScript | Headless agent harness packaged as a container image |
| `scripts/` | PowerShell / Node | Build, test, image, and smoke helpers |

## Prerequisites

- Rust (stable) and Cargo
- Node.js 22+ and npm
- Docker Desktop or Rancher Desktop with BuildKit enabled
- A TrustedTokens (or other OpenAI-compatible) API key
- A GitHub personal access token (classic) with `read:packages` for the private
  `@playspawn-games` npm package

## Quick start

```powershell
# 1. Configure the private registry token (scripts read PLAYSPAWN_NODE_AUTH)
$env:PLAYSPAWN_NODE_AUTH = "ghp_..."

# 2. Install dependencies
./scripts/install.ps1

# 3. Build the runtime image
./scripts/build-image.ps1

# 4. Start the backend and frontend dev server
./scripts/dev.ps1
```

Open http://localhost:5173, configure the provider in Settings, then create a run.

Detailed setup, token creation, and troubleshooting live in
[`docs/setup.md`](docs/setup.md).
