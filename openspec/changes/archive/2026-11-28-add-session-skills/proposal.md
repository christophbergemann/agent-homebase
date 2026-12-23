## Why

The runtime already has a skill loader and a `skill` tool, but Agent Homebase never exposes them: `AGENT_SKILL_DIRS` is always empty and sessions cannot express which skills they want. Users need a safe, explicit way to opt into capabilities per session instead of baking every integration into every agent run.

## What Changes

- Add a filesystem-backed **skill catalog** under `skills/<name>/SKILL.md`, with optional `skill.json` metadata for required environment secrets.
- Allow a session to select zero or more skills **at creation time**; selections are persisted and returned with the session.
- Add a first built-in **Firecrawl** skill (the linked SKILL.md is Firecrawl, not Firebase) that teaches the agent to use the preinstalled Firecrawl CLI.
- Copy selected skills into the session workspace before each turn and set `AGENT_SKILL_DIRS` so the runtime’s existing skill loader discovers only the selected skills.
- Add configurable, encrypted per-skill secrets. The first one is `FIRECRAWL_API_KEY`, editable in Settings and never returned in plaintext.
- Inject configured skill secrets into the turn container environment and fail the turn with an actionable error when a required secret is missing.
- Add `GET /api/skills` and `PUT /api/skills/{name}/secrets` for the catalog and secret configuration.
- Extend session creation/listing/detail DTOs with selected skills.
- Update the runtime system prompt so agents know skills may be available and should load them through the `skill` tool.
- Install the Firecrawl CLI into the runtime image so the Firecrawl skill works without network-time installation or browser authentication.

## Capabilities

### New Capabilities

- `agent-skills`: Skill catalog, per-session skill selection, encrypted skill secrets, skill file staging, and runtime environment injection.

### Modified Capabilities

- `agent-sessions`: Session creation accepts skill names, sessions persist and expose their selected skills, and turn execution receives the session’s skill set.
- `container-execution`: Selected skill directories are staged into the session workspace, `AGENT_SKILL_DIRS` is set for selected skills, and configured secret environment variables are injected.
- `runtime-harness`: The harness prompt describes optional skills, the skill tool remains available, and the runtime image includes the Firecrawl CLI.

## Impact

- **Database**: additive migration for `sessions.skills` and a `skill_secrets` table keyed by skill and environment variable.
- **Backend**: new skill service/catalog scanning, skill routes, encrypted secret storage, session DTO/model changes, orchestrator environment and workspace staging, and failure handling for missing required secrets.
- **Frontend**: new-session form with skill toggles, skill badges on session detail, and a Firecrawl API-key field in Settings.
- **Runtime image**: install `firecrawl-cli` globally and document image rebuild; update the system prompt to mention skills.
- **Security**: skill API keys are encrypted at rest and injected only into turn containers; they must never appear in labels, logs, skill files, or site output.
- **Docs/tests**: catalog/secret tests, session selection tests, container env/staging tests, Firecrawl skill image check, frontend tests, and setup/README updates.
