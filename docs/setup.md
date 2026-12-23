# Setup and operations

Agent Homebase is a local control plane for running agents on this machine:

- **Rust backend** (`backend/`) — HTTP API, SQLite state, Docker orchestration.
- **React console** (`frontend/`) - provider settings, sessions, queue control, run history.
- **Runtime harness** (`runtime/`) - one-shot NestJS agent process packaged as a container.

Every run is a session turn. Each turn gets its own container, per-turn output directory, and
log file, while the session keeps its workspace and state between turns.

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
./scripts/start.ps1
```

Open <http://127.0.0.1:8080>. SPA deep links fall back to `index.html`; missing assets still
return 404.

To expose on Tailscale:

```powershell
./scripts/start.ps1 -Expose
```

Or set `HOMEBASE_EXPOSE=true` and run the backend directly. The default bind changes from
`127.0.0.1:8080` to `0.0.0.0:8080` when exposed, and HTTP Basic auth is required. If
`HOMEBASE_BIND` is explicitly loopback, expose overrides it to `0.0.0.0` on the same port. For a
tighter bind, set `HOMEBASE_BIND` to the Tailscale address from `tailscale ip -4`, for example
`100.64.0.10:8080`.

## 5. Configure the provider

In **Settings**:

- **Base URL**: `https://api.trustedtokens.eu/v1` by default. The backend trims a trailing
  slash and appends `/chat/completions`.
- **Model**: the default model for runs without an override. Once the provider is saved, the
  field becomes a dropdown filled from the provider's `/models` endpoint; use **Refresh models**
  to reload it. If the list cannot be fetched, a manual model id is still accepted. The session
  composer's model override uses the same list, with **Provider default** first.
- **API key**: stored encrypted with AES-256-GCM; the API only returns a masked hint.
- **Test saved connection**: sends a one-token chat completion request with a 15-second timeout.

Save the settings and test the connection. Create a **session**, optionally toggle skills, then
send its first turn from the session page. The **Runs** page is a read-only history of turns;
standalone run creation is not available.

The first built-in skill is **Firecrawl** (the supplied onboarding link is Firecrawl, not Google
Firebase). Add its API key under **Settings → Skills**; a session that selects Firecrawl cannot
start a turn until `FIRECRAWL_API_KEY` is configured.

## Configuration

Environment variables are read at startup (a `.env` in the backend working directory is also
loaded).

| Variable | Default | Purpose |
| --- | --- | --- |
| `HOMEBASE_BIND` | `127.0.0.1:8080` | API bind address; `0.0.0.0:8080` when exposed |
| `HOMEBASE_EXPOSE` | `false` | Bind externally and require Basic auth |
| `HOMEBASE_AUTH_USERNAME` | `admin` | Single-user name when auth is enabled |
| `HOMEBASE_AUTH_PASSWORD` | unset | Password (at least 12 characters) for auth |
| `HOMEBASE_DATA_DIR` | `<repo>/data` | SQLite DB, secret key, runs |
| `HOMEBASE_RUNTIME_IMAGE` | `homebase/agent-runtime:0.1.0` | Runtime image |
| `HOMEBASE_MAX_CONCURRENT_RUNS` | `2` | Initial parallelism when no scheduler setting exists |
| `HOMEBASE_MAX_PARALLELISM_CEILING` | `16` | Upper bound for the runtime parallelism setting |
| `HOMEBASE_AGENT_MAX_STEPS` | `160` | Maximum agent loop turns before the run fails as incomplete |
| `HOMEBASE_RUN_TIMEOUT_SECS` | `900` | Backend wall-clock cap |
| `HOMEBASE_CONTAINER_MEMORY_BYTES` | `2147483648` | Per-container memory limit |
| `HOMEBASE_CONTAINER_CPUS` | `2` | Per-container CPU limit |
| `HOMEBASE_CONTAINER_PIDS` | `512` | Per-container PID limit |
| `HOMEBASE_CAPTURE_FILE_LIMIT_BYTES` | `26214400` | Per-file capture limit |
| `HOMEBASE_CAPTURE_TOTAL_LIMIT_BYTES` | `104857600` | Per-run capture limit |
| `HOMEBASE_LOG_LIMIT_BYTES` | `10485760` | Captured log limit |
| `HOMEBASE_SESSION_STATE_LIMIT_BYTES` | `20971520` | Maximum session state file size |
| `HOMEBASE_SESSION_FILE_LIMIT_BYTES` | `26214400` | Maximum size of one uploaded session file |
| `HOMEBASE_SESSION_FILES_TOTAL_LIMIT_BYTES` | `104857600` | Maximum total uploaded bytes per session |
| `HOMEBASE_SESSION_FILES_MAX_COUNT` | `50` | Maximum number of uploaded files per session |
| `HOMEBASE_STATIC_DIR` | `<repo>/frontend/dist` | Built SPA |
| `HOMEBASE_SKILLS_DIR` | `<repo>/skills` | Skill catalog directory |
| `HOMEBASE_CORS_ORIGIN` | unset | Optional explicit CORS origin |
| `HOMEBASE_KEEP_CONTAINERS` | `false` | Keep containers after a run |
| `HOMEBASE_SECRET_KEY` | unset | Base64 32-byte key; otherwise `data/secret.key` is generated |
| `DOCKER_HOST` | platform default | Docker daemon endpoint |

## Access protection and Tailscale

The default bind is loopback and no authentication is required. When exposing the service,
Agent Homebase enables single-user HTTP Basic auth for **all routes**, including the SPA, API,
site previews, artifacts, and `/api/health`.

Set a password in `backend/.env` (the file is git-ignored):

```ini
HOMEBASE_AUTH_USERNAME=admin
HOMEBASE_AUTH_PASSWORD=use-a-long-random-password
```

The password must be at least 12 characters. Then start exposed:

```powershell
./scripts/start.ps1 -Expose
```

For development, `./scripts/dev.ps1 -Expose` sets the same flag. Use the production-style backend
for Tailscale access because Vite itself is not protected.

The exposed default binds `0.0.0.0:8080`. If you want to listen only on the Tailscale interface,
set `HOMEBASE_BIND` to the address from `tailscale ip -4`:

```ini
HOMEBASE_BIND=100.64.0.10:8080
```

Startup fails if the bind is non-loopback or `HOMEBASE_EXPOSE=true` and no password is set. The
browser will show the native Basic auth prompt once. Basic auth protects access but does not add
TLS; Tailscale already encrypts traffic between tailnet devices. Do not expose the service on an
untrusted LAN without a TLS reverse proxy or Tailscale Serve. Restart the backend after changing
the username or password.

## Persistent sessions

A session is an ongoing conversation. Each user message appends a **turn**, and each turn gets a
fresh container; the container is stopped and removed when the turn finishes. Between turns the
session keeps:

- `data/sessions/<id>/workspace/` — a persistent workspace mounted at `/workspace` on every turn.
- `data/sessions/<id>/state.json` — the agent transcript/state, stored unencrypted on local disk.
- `data/sessions/<id>/logs/<turn-id>.txt` — per-turn logs.
- `data/sessions/<id>/workspace/.homebase/turns/<turn-id>/` — per-turn input, state copy,
  `state-out.json`, and captured `output/`.

Each turn restores the prior state before sending the new prompt and exports updated state after
a successful loop. A session can have at most one queued or executing turn at a time; appending
another turn while it is busy returns a conflict instead of queueing it. Different sessions may
run in parallel up to the global parallelism limit. The session title is generated by the
configured model from the first prompt, with a local extraction fallback when the model is
unavailable.

The UI defaults to the latest turn's site/data output. Older turns are available from a history
selector; prompts/status are secondary. Deleting a terminal turn removes that turn's data but
keeps the workspace/state. Deleting a session requires no active or queued turn and removes the
whole session directory.

Session state is internal: no API serves it, and it is not part of the site/artifact output. A
failed state promotion marks the turn `failed` and preserves the previous session state.

Session endpoints:

| Method | Path | Purpose |
| --- | --- | --- |
| `POST` | `/api/sessions` | Create a session |
| `GET` | `/api/sessions` | List sessions |
| `GET` | `/api/sessions/:id` | Session detail with ordered turns |
| `DELETE` | `/api/sessions/:id` | Delete an idle session |
| `POST` | `/api/sessions/:id/turns` | Append a turn (rejected while the session is busy) |
| `GET` | `/api/queue` | Queue status, positions, and running turns |
| `PUT` | `/api/queue/settings` | Change `maxParallelism` at runtime |
| `POST` | `/api/queue/pause` | Stop starting new turns |
| `POST` | `/api/queue/resume` | Resume starting turns |

Turn deletion uses `DELETE /api/runs/:id`; for a session turn it removes only that turn's data.
Upgrade the backend and runtime image together: session turns require the state restore/export
contract. Back up `data/homebase.db` before upgrading: the migration converts standalone runs
into one-turn sessions and cannot be rolled back in place. Rollback requires restoring the
previous backend/image pair and the database backup.

## Run queue and parallelism

Queued turns are stored in SQLite, so they survive backend restarts. The scheduler starts the
oldest queued turn first (FIFO) and allows at most one queued or executing turn per session.
The default parallelism is `2`; change it at runtime on the **Queue** page or with
`PUT /api/queue/settings`. Lowering the limit does not stop running turns; it only prevents new
starts until the executing count drops below the limit.

Pausing the queue stops new starts but lets running turns finish. The paused state is persisted
and remains in effect after a restart. Cancelling a queued run removes it from the queue
immediately. A backend restart fails an executing run whose container is gone; claimed runs are
never silently requeued.

If the backend crashes after claiming a run but before creating its container, the run is marked
`failed` during reconciliation. This avoids replaying prompts that may already have produced
side effects.

## Skills

Skills are opt-in capability bundles selected when a session is created. The backend scans
`HOMEBASE_SKILLS_DIR` for `<skill>/SKILL.md` files (the same frontmatter format the runtime uses)
and optional `<skill>/skill.json` metadata declaring required environment secrets. Selected
skills are copied into `data/sessions/<id>/workspace/.homebase/skills/` before each turn and
advertised to the runtime with `AGENT_SKILL_DIRS`; the agent loads one through the `skill` tool.

Skill API keys are stored encrypted, shown only as a masked hint, and injected into the turn
container environment. They are never returned in plaintext, written to labels, or included in
captured output. A missing required secret fails the turn before a container is created.

The built-in `firecrawl` skill uses the preinstalled `firecrawl-cli@1.30.0` for
**search and selected page scrapes only**. `FIRECRAWL_API_KEY` is optional: without it, search
and scrape use the rate-limited keyless free tier; with it, requests get the account limits.
**Settings → Skills** has a **Use stored key** toggle. Turning it off keeps the encrypted key
stored but stops sending it, so you can switch between keyed and keyless without deleting it.
PDFs are never sent to Firecrawl parse: the image includes `poppler-utils`, and the skill uses
`pdftotext` locally after downloading a public PDF with `curl`. Rebuild the runtime image after
pulling this change so the CLI and PDF tools are present:

```powershell
./scripts/build-image.ps1
```

The skill tells the agent to keep evidence under `/workspace/.firecrawl/` and embed retrieved
data in the self-contained site. It does not run interactive login or initialization. The image
wrapper rejects Firecrawl `parse`, `crawl`, `map`, `interact`, `agent`, `monitor`,
`batch-scrape`, and `research`; only `search` and `scrape` pass through so credit use stays
predictable.

The built-in `elevenlabs` skill covers text-to-speech, sound effects, music, transcription,
voice conversion, dubbing, and conversational agents. It calls
`https://api.elevenlabs.io/v1` with `curl` and the injected `ELEVENLABS_API_KEY`. The key is
**required**: save it under **Settings → Skills** before starting a session that selects the
skill. The New Session dialog blocks starting until it is configured, and the keyless toggle
is hidden for required-only skills. Generated media and transcripts belong under
`/workspace/.elevenlabs/`; files used by the site are copied into the output directory and
referenced relatively, because the sandboxed site cannot call the network.

The upstream ElevenLabs skills (MIT) are vendored under `skills/elevenlabs/library/` for API
details. Their installer, CLI login, and SDK installation steps do not apply here: the key is
provided by the backend, there is no browser, and the container does not install packages.
No runtime image rebuild is needed for ElevenLabs because `curl` is already present.

## Tasks

Tasks are reusable briefs for recurring work. Each task stores a name, an optional description,
instructions, and a list of pre-selected skills. Manage them under **Tasks**; the empty state
offers editable starters for **Generate a report** and **Public tender analysis**.

Starting a session with a task:

- pre-selects the task's skills in the New Session dialog, still adjustable per session;
- prepends the task instructions to the first message (`instructions`, a blank line, then the
  message you type), so the run prompt is the composition;
- snapshots the task name and instructions on the session, so later edits or deleting the task
  never change existing sessions;
- shows a task badge on the session and keeps your own message in the turn history.

Only the first turn is composed. Follow-ups send only what you type and rely on the conversation
history. Session titles are generated from your message, not the task instructions. The run
stores both the composed prompt and your original message; the run detail page shows the message
with an expandable **Full prompt sent to the agent**.

## Scheduled tasks

Scheduled tasks run a user-defined prompt and tool set on a cadence. Cadences are either an
interval in minutes/hours/days (minimum 5 minutes) or a daily `HH:MM` time in the server's local
timezone. Each schedule stores `next_run_at`, `last_run_at`, and the last error.

Runs use a persistent internal session per schedule, so the agent can update the same document or
site across runs. The session is created on the first trigger (or **Run now**) with the schedule
name as its title and the selected skills. Editing a schedule's skills updates that session.
Scheduled sessions are hidden from the main Sessions list and opened from the schedule card.
Deleting a schedule keeps the session by moving it to the normal Sessions list.

Scheduling is low priority:

- interactive queued runs start before scheduled runs;
- at most one scheduled run executes at a time;
- a scheduled run waits while an interactive run is waiting;
- a schedule skips an occurrence if its previous turn is still active.

**Run now** queues an immediate low-priority run without changing the next scheduled time. The
scheduler checks for due tasks every 30 seconds. Missed occurrences while the backend was down
run once when it returns.

### Telegram notifications

Configure a bot token and chat id under **Settings → Telegram**. The token is encrypted with the
same secret store as provider/skill keys and never returned to the browser. A test message button
verifies delivery.

Each schedule chooses one mode:

- **Off** — no messages.
- **Every run** — the backend sends the final `response.md` text, or the failure/cancellation
  error, after every run. Delivery failures appear as `telegram` events on the run and do not
  change the run status.
- **Important updates** — you provide criteria. The run prompt includes those criteria and the
  path to the in-image helper `/opt/homebase/telegram/send.mjs`. The backend injects
  `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID` only for these runs; the agent decides whether to
  send a message. If Telegram is not configured, the prompt tells the agent to skip notifications.

## Session files

Each session can carry user attachments. They are stored in
`data/sessions/<id>/workspace/files/` and bind-mounted at `/workspace/files` for every turn, so
the agent can read them with its local tools. The system prompt tells the agent to inspect
attachments first and treat them as read-only.

Upload from the session view with **Add files** or by dropping files on the files panel or the
composer; the New Session dialog also accepts attachments for the first message. The panel
lists each file's name, size, and upload time, with **Download** and **Remove** actions.

Uploads are written atomically, duplicate names receive a ` (1)` suffix, and names containing
path separators, control characters, or `:` are rejected, as are Windows-reserved stems such
as `CON` and `LPT1`. Limits are configurable:

- `HOMEBASE_SESSION_FILE_LIMIT_BYTES` — per file, default 25 MB
- `HOMEBASE_SESSION_FILES_TOTAL_LIMIT_BYTES` — per session, default 100 MB
- `HOMEBASE_SESSION_FILES_MAX_COUNT` — per session, default 50

Files persist across turns and state resets, are not captured as run artifacts, and are
removed with the session.

## Run output and site preview

A successful run now produces a static website, not a Markdown-first response:

- `output/index.html` is the required entry point. CSS, JS, images, fonts, and other assets are
  captured alongside it and referenced with relative paths.
- The harness instructs the agent to use HTML/CSS/JS for equations, images, and dynamic
  graphics. If the agent only returns chat text, the harness writes a minimal HTML fallback.
- `output/response.md` is optional secondary text for compatibility and fallback viewing.
- `output/result.json`, `transcript.json`, and `trace.json` keep their previous meanings.
- If `index.html` is missing, unreadable, or exceeds the capture limits, the run fails with a
  missing/oversized-site error. Secondary assets that exceed limits are skipped without failing
  an otherwise valid run.

The harness writes the text fallback only when the agent loop finished normally (`stop`) but did
not produce `index.html`. A loop that stops at the step limit, exceeds its attempt budget, or is
cancelled is recorded as `failed`; partial site files and the trace remain available for
diagnosis. Set `HOMEBASE_AGENT_MAX_STEPS` (default `160`) to tune the step budget.

On a follow-up turn, the backend seeds the new `output/` directory with the previous successful
site before the container starts, excluding harness files such as `result.json` and
`transcript.json`. The prompt tells the agent to update those files in place and keep their
assets. This prevents a follow-up that only returns text from replacing a working application
with the fallback page.

The run detail page embeds the site in a sandboxed iframe at
`/api/runs/<id>/site/`. The backend serves only manifest-listed files and adds:

- `sandbox allow-scripts allow-downloads` in the CSP and in the iframe (no same-origin, top
  navigation, forms, or popups; user-initiated downloads are allowed).
- `connect-src 'self'`, so site JavaScript can fetch files packaged with the site but not
  external hosts; embed remote data instead.
- `Access-Control-Allow-Origin: *` and `Cross-Origin-Resource-Policy: cross-origin` on site
  files, because the sandboxed iframe has an opaque origin. This lets ES module scripts and
  local fetches load; the sandbox still prevents credentialed access.
- `frame-ancestors 'self'` keeps the preview inside the console.
- `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, and
  `Cache-Control: no-store`.

Opening the site in a new tab keeps the response-level sandbox. External CDN assets are allowed
for scripts/styles/fonts/images, but page data must be embedded. Pre-change runs without
`index.html` still show their `response.md` as a Markdown fallback.

Upgrade the backend and runtime image together: the new backend requires a captured
`index.html` for new runs. To roll back, stop the backend, redeploy the previous backend and
image pair, and leave captured site files in place; they are inert without the site route.

## Data and security model

- `data/homebase.db` - SQLite in WAL mode, including queued turns and scheduler settings.
- `data/secret.key` - generated AES key (owner-only ACL where possible).
- `data/sessions/<id>/workspace/` - persistent session workspace mounted at `/workspace`.
- `data/sessions/<id>/workspace/.homebase/turns/<turn-id>/output/` - the only captured
  directory for a turn; site entry and assets live here.
- `data/sessions/<id>/workspace/.homebase/skills/<skill>/` - staged skill instructions for a
  session that selected skills; never part of captured site output.
- `data/sessions/<id>/state.json` - unencrypted session transcript/state.
- `data/sessions/<id>/logs/<turn-id>.txt` - per-turn logs.

Standalone run workspaces under `data/runs/` are moved into synthetic sessions the first time the
new backend starts. No API creates standalone runs.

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
creates a run, and verifies the captured site, headers, logs, and deletion:

```powershell
./scripts/smoke.ps1
```

For a richer manual check, the fixture in `scripts/site-fixture/` contains HTML, CSS, JavaScript,
MathML, an image, and a canvas. Copy it into a running run's `workspace/output/` before the
container finishes, then open the run detail to verify the iframe.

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
| Turn stays `running` with no logs | Provider URL/timeout; inspect `data/sessions/<id>/logs/<turn-id>.txt` and `docker logs <container>` |
| Turn fails with "step limit before finishing" | Raise `HOMEBASE_AGENT_MAX_STEPS` or narrow the task |
| Turn fails with "attempt time budget" | The agent loop hit its per-attempt timeout; inspect the trace and provider latency |
| Run fails with “index.html was not produced” | The agent must build the site; check the prompt and container logs |
| Run fails with “index.html exceeds the capture size limit” | Raise `HOMEBASE_CAPTURE_FILE_LIMIT_BYTES` or shrink the entry file |
| Site is blank or assets 404 | Check the artifact manifest; only captured, non-skipped files are served |
| Site scripts cannot fetch external data | Expected; `connect-src 'self'` allows local site files only, so embed external data in the page |
| Site cannot access parent/cookies/storage | Expected; the iframe is sandboxed without same-origin |
| Session turn fails with “state could not be persisted” | Inspect the turn logs and `state-out.json`; the prior state was kept |
| Session cannot be deleted | Finish or cancel the active/queued turn first |
| Sending a turn returns a conflict | The session already has a queued or executing turn; wait for it to finish |
| Turn fails with "requires Firecrawl API key" | Add the key under **Settings → Skills** |
| New Session will not start with ElevenLabs selected | Save `ELEVENLABS_API_KEY` under **Settings → Skills**; the key is required, not optional |
| ElevenLabs returns 401 | Rotate the key in **Settings → Skills**; the agent never asks for browser sign-in |
| Task instructions are missing from a follow-up | Only the first turn composes the task; start a new session to reuse the task |
| A session uses outdated task text | Sessions snapshot the task at creation; edit the task and start a new session |
| Firecrawl skill cannot find the CLI | Rebuild the runtime image; the CLI is installed in the image |
| Firecrawl CLI reports unauthorized | Rotate the key in **Settings → Skills** and start a new turn |
| Queue is paused and nothing starts | Open **Queue** and choose **Resume queue** |
| Queued turn does not start | Check the queue limit, paused state, and that the provider is configured |
| Run stays active after the site is finished | The backend now detects `output/result.json`, stops a lingering container, and finalizes from the harness result |
| Scheduled task does not fire | Check it is enabled, the next run time, provider settings, and that the queue is not paused |
| Scheduled run is waiting | Expected: interactive turns go first and only one scheduled run executes at a time |
| Telegram message was not sent | Check Settings → Telegram, the schedule's mode, and the run's `telegram` events |
| Important-update Telegram message is missing | Confirm Telegram is configured and the agent judged the update against your criteria |
| A follow-up does not remember earlier work | Check `data/sessions/<id>/state.json` exists and the turn logs show no restore failure |
| SPA route returns 404 | Rebuild `frontend/dist`; the backend serves it when present |
| Port 8080 already in use | Change `HOMEBASE_BIND` and the Vite proxy target |

## Manual acceptance checklist

- Configure a provider and pass the connection test.
- Create a session with no skills and send a turn; observe `queued → preparing → starting → running → succeeded`.
- Add a Firecrawl API key under **Settings → Skills**, create a session with Firecrawl enabled,
  and confirm a turn can run a `firecrawl search` command.
- Add an ElevenLabs API key under **Settings → Skills**, create a session with ElevenLabs
  enabled, and confirm a turn can generate speech and embed the audio in the site.
- Create a session with ElevenLabs enabled but no key; confirm the New Session dialog blocks
  starting and points to Settings.
- Create a session with Firecrawl but no key; confirm the turn fails before a container starts.
- Create a task from a starter, start a session from it, and confirm the agent receives the task
  instructions followed by your message while the turn history shows only your message.
- Edit the task and confirm the existing session keeps its snapshot; delete the task and
  confirm the session still opens.
- Create a scheduled task, use **Run now**, and confirm it queues behind interactive work, opens
  its hidden session, and appears in Runs with a scheduled badge.
- Configure Telegram, enable "every run", and confirm the run emits a Telegram event and message.
- Switch a schedule to important updates with criteria and confirm the prompt includes the
  notification policy.
- Create a second session and confirm both turns can run in parallel when the limit allows.
- Pause the queue, add another turn, confirm it waits, then resume and confirm it starts.
- Append a second turn while one is queued; confirm the request is rejected instead of queued.
- Lower and raise `maxParallelism` from the Queue page; confirm running turns are not interrupted.
- Open the run site, `index.html`, `result.json`, `transcript.json`, and `trace.json`.
- Confirm the iframe renders equations, images, and canvas graphics, and that site JavaScript
  cannot read the parent DOM, cookies, or localStorage.
- Open the site in a new tab and confirm it remains sandboxed.
- Confirm a legacy run with only `response.md` still shows the Markdown fallback.
- Create a session, run two turns, and confirm the second turn remembers the first and reuses its workspace.
- Confirm each turn created a new container and the previous container is gone.
- Confirm the session view defaults to the latest turn's site/data output.
- Delete a terminal turn and confirm the session workspace/state remain.
- Delete the session and confirm its directory and turns are removed.
- Cancel an active run; confirm it ends `cancelled` and the container is removed.
- Restart the backend with an active run; confirm reconciliation adopts or fails it.
- Trigger a timeout with a slow provider; confirm the run ends `failed` with a timeout error.
- Confirm no token or API key appears in `git status`, logs, labels, or image history.
