# Agent Homebase

A local web console for running agents on this machine. Session turns execute in disposable
Docker containers using a headless runtime built on
`@playspawn-games/agent-runtime-base`, talk to a configurable OpenAI-compatible
provider (default: TrustedTokens), and build a static website that the console
previews in a sandboxed iframe. Persistent sessions add follow-up turns, keep the
workspace/transcript between containers, and pass through a durable FIFO queue.

## Subprojects

| Directory | Stack | Role |
| --- | --- | --- |
| `backend/` | Rust (axum, sqlx, bollard) | HTTP API, run orchestration, SQLite, Docker |
| `frontend/` | React + Vite + TypeScript | Web console |
| `runtime/` | NestJS + TypeScript | Headless agent harness packaged as a container image |
| `scripts/` | PowerShell / Node | Build, test, image, and smoke helpers |

## Run output

Each successful run captures a static site at `output/index.html` plus relative assets.
Follow-up turns start with the previous successful site copied into their output directory, so
agents update the existing site in place instead of rebuilding it from scratch. The harness
falls back to a minimal HTML page if the agent only returns text. The run detail embeds the site
in an iframe with `sandbox="allow-scripts allow-downloads"`, a `sandbox` CSP, blocked external
fetch/XHR, and no same-origin access to the console. `output/response.md` is optional and used
only as a fallback for legacy/text-only runs.

The fixture in `scripts/site-fixture/` demonstrates HTML, CSS, JavaScript, MathML, an
image, and a canvas.

## Sessions

Sessions are persistent conversations and the only way to create work. Each user message
appends a turn; each turn starts a fresh container, restores the session transcript and
workspace, runs, and removes the container. The session workspace and unencrypted state file
persist under `data/sessions/<id>/`. A session can have only one queued or executing turn at a
time: sending another while it is busy returns a conflict. Different sessions run in parallel up
to the configured limit. The session view defaults to the latest turn's site/data output, with
older turns available from a history selector.

Queued turns are durable in SQLite and survive restarts. The **Queue** page shows FIFO positions
and running turns, and lets you pause/resume starts, change parallelism at runtime, and cancel
waiting work. Pausing does not stop turns that are already running. The default parallelism is 2.

## Skills

Skills are opt-in capability bundles chosen when a session is created. The backend discovers
`skills/<name>/SKILL.md` from `HOMEBASE_SKILLS_DIR` (default `skills/`) and stages only the
selected skills into the session workspace for the runtime’s `skill` tool. Skill credentials are
encrypted at rest and configured under **Settings → Skills**.

The first built-in skill is **Firecrawl** (the linked onboarding document is Firecrawl, not
Google Firebase). It is used for search and selected page scrapes only; PDFs are parsed locally
with `pdftotext` from `poppler-utils`. The image blocks Firecrawl parse/crawl/map/interact and
other expensive commands, allowing only search and selected scrapes. `FIRECRAWL_API_KEY` is
optional; without it, search/scrape use the rate-limited keyless tier. A **Use stored key**
toggle in Settings switches between keyed and keyless while keeping the encrypted key stored.
Rebuild the runtime image after updating so the CLI and PDF tools are present.

The built-in **ElevenLabs** skill adds text-to-speech, sound effects, music, transcription,
voice conversion, dubbing, and conversational voice agents. It calls the ElevenLabs REST API
with `curl`, using `ELEVENLABS_API_KEY`. Unlike Firecrawl, the key is required: the New Session
dialog blocks starting a session that selects ElevenLabs until the key is saved under
**Settings → Skills**, and the keyless toggle is hidden. The upstream ElevenLabs skill
references (MIT) are vendored under `skills/elevenlabs/library/`; no CLI install, browser
login, or package installation runs in the container.

## Tasks

Tasks are reusable briefs for recurring work such as report generation or public tender
analysis. Create and edit them under **Tasks**; each task has a name, optional description,
instructions, and pre-selected skills. The empty Tasks page offers report and tender-analysis
starters that prefill the form.

Starting a session from a task prepends the task instructions to your first message
(`instructions\n\nmessage`), pre-selects the task's skills (still adjustable), and shows a task
badge on the session. The session snapshots the task name and instructions, so editing or
deleting a task later does not change existing sessions. Only the first turn is composed;
follow-ups send only what you type and rely on the conversation history. Session titles are
generated from your message, not the task text.

## Scheduled tasks

**Scheduled** tasks run a prompt on a cadence: every N minutes/hours/days, or daily at a server
time. Each schedule owns a persistent internal session, so it can keep state and update the same
document or site across runs. Scheduled runs are low priority: interactive turns are queued
first, and only one scheduled run executes at a time. Use **Run now** to test a schedule.

Each schedule can send Telegram updates: either after every run (sent by the backend) or only on
important updates, where you describe the criteria and the agent decides whether to send. Add a
bot token and chat id under **Settings → Telegram**; the token is encrypted at rest. Scheduled
sessions stay out of the main Sessions list and are opened from the schedule card. Deleting a
schedule keeps its workspace session by moving it to Sessions.

Deleting a terminal turn removes that turn's data but preserves the session workspace/state.
Deleting a session removes everything and requires no active or queued turns. Standalone run
creation has been removed; existing standalone runs are migrated into one-turn sessions.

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

Open http://localhost:5173, configure the provider in Settings, then create a session, choose
any skills, and send its first turn. Use the Queue page to watch positions and control
parallelism. Add the Firecrawl key under Settings if you enable that skill.

Attach files in the session view (Add files or drag and drop) or while creating a session.
Attachments are stored in the session workspace and mounted at `/workspace/files` for every
turn, so the agent can read them with its local tools.

## Exposing on Tailscale

Loopback access is the default. To expose the production backend with single-user HTTP Basic
auth, set a password in `backend/.env` and start with the expose flag:

```powershell
HOMEBASE_AUTH_PASSWORD=use-a-long-random-password
./scripts/start.ps1 -Expose
```

`HOMEBASE_EXPOSE=true` or `homebase-backend.exe --expose` does the same. The exposed default binds
`0.0.0.0:8080`; set `HOMEBASE_BIND` to your `tailscale ip -4` address to listen only on Tailscale.
Startup fails if the bind is external and no password is set. See
[`docs/setup.md`](docs/setup.md) for details.

Detailed setup, token creation, and troubleshooting live in
[`docs/setup.md`](docs/setup.md).
