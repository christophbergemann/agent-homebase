# Setup and operations

Agent Homebase is a local control plane for running agents on this machine:

- **Rust backend** (`backend/`) — HTTP API, SQLite state, Docker orchestration.
- **React console** (`frontend/`) — provider settings, run list, run detail.
- **Runtime harness** (`runtime/`) — one-shot NestJS agent process packaged as a container.

Each run gets its own container, workspace, output directory, and log file.

## Prerequisites

| Tool | Notes |
| --- | --- |
| Rust stable | `rustup` toolchain with the MSVC linker on Windows |
| Node.js 22+ | Node 24 is fine for development |
| Docker | Docker Desktop or Rancher Desktop with BuildKit; the daemon must be reachable by the backend |
| GitHub token | Read access to the private `@playspawn-games` npm package |
| Provider key | TrustedTokens API key (or any OpenAI-compatible endpoint) |

## 1. GitHub Packages token

The runtime depends on `@playspawn-games/agent-runtime-base@0.1.0` from GitHub Packages.
GitHub documents **personal access tokens (classic)** as the supported token type for npm.

1. Open <https://github.com/settings/tokens/new>.
2. Note: `agent-homebase npm read`.
3. Expiration: 90 days (or your organization's maximum).
4. Scopes: select **`read:packages`** only. Do not grant write/delete scopes.
5. Generate and copy the `ghp_...` value once.
6. If `playspawn-games` uses SAML SSO, open the token list and click **Configure SSO →
   Authorize** for the organization.

Set the token in your user environment (never commit it). This project uses
`PLAYSPAWN_NODE_AUTH`; the helper scripts map it to `NODE_AUTH_TOKEN` for the scoped
`runtime/.npmrc`:

```powershell
[Environment]::SetEnvironmentVariable("PLAYSPAWN_NODE_AUTH", "ghp_your_token", "User")
```

Append these lines to `%USERPROFILE%\.npmrc` (create the file if needed):

```ini
@playspawn-games:registry=https://npm.pkg.github.com
//npm.pkg.github.com/:_authToken=${PLAYSPAWN_NODE_AUTH}
```

Do not add a global `always-auth=true`; it can send the token to npmjs.org.

Verify access in a new terminal:

```powershell
npm view @playspawn-games/agent-runtime-base@0.1.0 version
```

Direct commands run from `runtime/` read that directory's `.npmrc`, which uses
`NODE_AUTH_TOKEN`; map it first:

```powershell
$env:NODE_AUTH_TOKEN = [Environment]::GetEnvironmentVariable("PLAYSPAWN_NODE_AUTH", "User")
```

- `0.1.0` — access works.
- `401`/`403` — missing scope, expired token, or missing SSO authorization.
- `404` — no access to the package (or a scope/registry mismatch). The package is published at
  `0.1.0`; verify the token has read access through the organization/package settings.

If the organization blocks classic PATs, use a fine-grained token: resource owner
`playspawn-games`, repository access `gametok`, permission **Packages: Read**.

## 2. Install dependencies

```powershell
./scripts/install.ps1
```

The script reads `PLAYSPAWN_NODE_AUTH` (or `NODE_AUTH_TOKEN`) from the environment. It installs
frontend and runtime dependencies and fetches Rust crates. It also generates a
`runtime/package-lock.json`; commit that file so container builds are reproducible.

## 3. Build the runtime image

```powershell
./scripts/build-image.ps1
```

The image is tagged `homebase/agent-runtime:0.1.0`. The script passes the token as a BuildKit
secret and checks `docker history` / image configuration to ensure it did not leak into a layer
or environment variable.

If you prefer to run Docker directly:

```powershell
$env:DOCKER_BUILDKIT = "1"
$tokenFile = New-TemporaryFile
Set-Content $tokenFile $env:NODE_AUTH_TOKEN -NoNewline
docker build --secret "id=npm_token,src=$tokenFile" -t homebase/agent-runtime:0.1.0 runtime
Remove-Item $tokenFile
```

The builder runs `npm ci` when a lockfile exists, otherwise `npm install`.

## 4. Run the app

Development (backend + Vite):

```powershell
./scripts/dev.ps1
```

Open <http://localhost:5173>. Vite proxies `/api` to `http://127.0.0.1:8080`.

Production-style (backend serves `frontend/dist`):

```powershell
./scripts/build.ps1
./backend/target/debug/homebase-backend.exe
```

Open <http://127.0.0.1:8080>. SPA deep links fall back to `index.html`; missing assets still
return 404.

## 5. Configure the provider

In **Settings**:

- **Base URL**: `https://api.trustedtokens.eu/v1` by default. The backend trims a trailing
  slash and appends `/chat/completions`.
- **Model**: the model id to use when a run does not override it.
- **API key**: stored encrypted with AES-256-GCM; the API only returns a masked hint.
- **Test saved connection**: sends a one-token chat completion request with a 15-second timeout.

Save the settings, test the connection, then create a run from the **Runs** page.

## Configuration

Environment variables are read at startup (a `.env` in the backend working directory is also
loaded).

| Variable | Default | Purpose |
| --- | --- | --- |
| `HOMEBASE_BIND` | `127.0.0.1:8080` | API bind address; keep it on loopback |
| `HOMEBASE_DATA_DIR` | `<repo>/data` | SQLite DB, secret key, runs |
| `HOMEBASE_RUNTIME_IMAGE` | `homebase/agent-runtime:0.1.0` | Runtime image |
| `HOMEBASE_MAX_CONCURRENT_RUNS` | `2` | Simultaneous containers |
| `HOMEBASE_RUN_TIMEOUT_SECS` | `900` | Backend wall-clock cap |
| `HOMEBASE_CONTAINER_MEMORY_BYTES` | `2147483648` | Per-container memory limit |
| `HOMEBASE_CONTAINER_CPUS` | `2` | Per-container CPU limit |
| `HOMEBASE_CONTAINER_PIDS` | `512` | Per-container PID limit |
| `HOMEBASE_CAPTURE_FILE_LIMIT_BYTES` | `26214400` | Per-file capture limit |
| `HOMEBASE_CAPTURE_TOTAL_LIMIT_BYTES` | `104857600` | Per-run capture limit |
| `HOMEBASE_LOG_LIMIT_BYTES` | `10485760` | Captured log limit |
| `HOMEBASE_STATIC_DIR` | `<repo>/frontend/dist` | Built SPA |
| `HOMEBASE_CORS_ORIGIN` | unset | Optional explicit CORS origin |
| `HOMEBASE_KEEP_CONTAINERS` | `false` | Keep containers after a run |
| `HOMEBASE_SECRET_KEY` | unset | Base64 32-byte key; otherwise `data/secret.key` is generated |
| `DOCKER_HOST` | platform default | Docker daemon endpoint |

## Data and security model

- `data/homebase.db` — SQLite in WAL mode.
- `data/secret.key` — generated AES key (owner-only ACL where possible).
- `data/runs/<id>/workspace/` — mounted at `/workspace` in the container.
- `data/runs/<id>/workspace/output/` — the only captured directory.
- `data/runs/<id>/logs.txt` — streamed container logs.

Containers run as UID/GID `10001`, with no published ports, no host networking, no Docker
socket mount, `no-new-privileges`, a read-only root filesystem, `/tmp` as tmpfs, and CPU,
memory, and PID limits. The API has no authentication in v1 and must remain loopback-only.

The provider API key is passed to the container as `OPENAI_API_KEY`; it is not placed in
labels, command lines, or logs. Anyone who can `docker inspect` a live container can read it,
which is consistent with the local single-user trust boundary.

## Local mock provider

For smoke tests without TrustedTokens:

```powershell
$env:HOST = "0.0.0.0"
$env:PORT = "4010"
node scripts/mock-openai.mjs
```

Use a base URL reachable from both the host and the container:

- Docker Desktop often resolves `http://host.docker.internal:4010/v1`.
- On this machine, the host LAN address (for example `http://192.168.1.20:4010/v1`) works from
  both sides. The provider test runs on the host, so a URL that only resolves inside containers
  will fail that test even though runs may work.

The full smoke script builds the image, starts the mock and backend, configures the provider,
creates a run, and downloads the response:

```powershell
./scripts/smoke.ps1
```

## Testing

```powershell
./scripts/test.ps1
```

This runs `cargo test`, `cargo fmt --check`, runtime Vitest tests, frontend Vitest tests, and
frontend lint. Rust clippy is part of the acceptance check:

```powershell
cd backend
cargo clippy --all-targets -- -D warnings
```

## Troubleshooting

| Symptom | Check |
| --- | --- |
| `npm error 401` installing the runtime | Token scope, expiration, SSO authorization, and `PLAYSPAWN_NODE_AUTH` being set |
| `npm error 404` for `@playspawn-games/agent-runtime-base` | Package publication, token access, scope spelling |
| Health badge says “Docker daemon unreachable” | Start Docker Desktop/Rancher Desktop; check `docker version` |
| Health badge says “Runtime image missing” | Run `scripts/build-image.ps1`; confirm `docker images` |
| Run fails immediately with “runtime image … missing” | Same as above; the backend never builds images at run time |
| Provider test fails but the URL works in a container | The test runs on the host; use a host-reachable address |
| Container cannot write to the workspace | Check Docker file sharing for `data/`; on Windows, keep the repo on a shared drive |
| Run stays `running` with no logs | Provider URL/timeout; inspect `data/runs/<id>/logs.txt` and `docker logs <container>` |
| SPA route returns 404 | Rebuild `frontend/dist`; the backend serves it when present |
| Port 8080 already in use | Change `HOMEBASE_BIND` and the Vite proxy target |

## Manual acceptance checklist

- Configure a provider and pass the connection test.
- Create a run; observe `queued → preparing → starting → running → succeeded`.
- Open `response.md`, `result.json`, `transcript.json`, and `trace.json`.
- Cancel an active run; confirm it ends `cancelled` and the container is removed.
- Restart the backend with an active run; confirm reconciliation adopts or fails it.
- Trigger a timeout with a slow provider; confirm the run ends `failed` with a timeout error.
- Confirm no token or API key appears in `git status`, logs, labels, or image history.
