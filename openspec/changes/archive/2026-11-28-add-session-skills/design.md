## Context

The runtime is built on `@playspawn-games/agent-runtime-base`, which already discovers skills from `AGENT_SKILL_DIRS`, renders an `<available_skills>` block into the system prompt, and exposes a `skill` tool that reads the selected skill's `SKILL.md`. Agent Homebase currently sets `AGENT_SKILL_DIRS` to an empty string, so skills exist in the runtime but are unreachable.

Sessions are the only creation surface and already have a persistent workspace and per-session state. The linked setup document is **Firecrawl** (`https://www.firecrawl.dev/agent-onboarding/SKILL.md`), not Google Firebase; this change uses Firecrawl as the first skill. Firecrawl provides a CLI (`firecrawl search`, `scrape`, `parse`, `interact`, `crawl`, `map`, `monitor`, `research`, `doctor`) authenticated by `FIRECRAWL_API_KEY`.

## Goals / Non-Goals

**Goals:**

- A generic skill catalog that can grow beyond Firecrawl.
- Session-scoped skill toggles chosen at session creation.
- Selected skills staged into the session workspace and discovered by the runtime.
- Encrypted, UI-configurable per-skill secrets with no plaintext API exposure.
- Firecrawl working end-to-end inside the runtime container.
- Clear failure when a selected skill's required secret is missing.

**Non-Goals:**

- Changing a session's skills after creation (v1 keeps the initial selection).
- Per-turn skill overrides.
- Marketplace/remote skill installation, team skill libraries, or skill versioning.
- MCP server configuration or hosted skill execution.
- Firebase/Google Cloud setup; that would be a separate skill.
- Letting the generated site perform network requests; Firecrawl is used by the agent, not the page.

## Decisions

### 1. Filesystem catalog with `SKILL.md` plus optional `skill.json`

The backend scans `HOMEBASE_SKILLS_DIR` (default `<repo>/skills`) for `<name>/SKILL.md`. `name` and `description` come from the same frontmatter the runtime uses. An optional `<name>/skill.json` declares environment requirements:

```json
{
  "env": [
    { "name": "FIRECRAWL_API_KEY", "label": "Firecrawl API key", "required": true }
  ]
}
```

The catalog is loaded at startup and exposed through `GET /api/skills`. Invalid or duplicate names are logged and skipped. Only catalog names can be selected; arbitrary paths are never accepted.

Alternatives:
- **Hard-coded registry**: simpler for one skill but makes adding skills a code change.
- **Remote skill registry**: unnecessary for a local single-user app and adds network/trust complexity.

### 2. Session skills are a validated JSON array fixed at creation

Add `sessions.skills TEXT NOT NULL DEFAULT '[]'`. `POST /api/sessions` accepts `skills: string[]`; the backend trims, de-duplicates, and validates every name against the catalog. Session list/detail responses include the selected names. Sessions created before this change default to no skills.

Skills are intentionally immutable after creation: the request is to toggle them at the start, and changing them mid-conversation would make prior tool behavior and state harder to reason about.

Alternatives:
- **Per-turn selection**: more flexible but complicates state, UI, and replay.
- **Global skill settings**: less explicit and risks leaking tools into sessions that did not request them.

### 3. Stage only selected skills into the session workspace

Before each turn, the backend copies selected skill directories into:

```text
data/sessions/<session-id>/workspace/.homebase/skills/<skill-name>/
```

and sets `AGENT_SKILL_DIRS=/workspace/.homebase/skills` when at least one skill is selected. With no skills, `AGENT_SKILL_DIRS` stays empty. The runtime's existing loader then renders only the selected `<available_skills>` block and the `skill` tool can read the staged `SKILL.md`.

The copy is refreshed from the catalog each turn, so catalog updates reach old sessions without changing their selection. The staging directory is outside the captured `output/` tree and is never served by the site API.

Alternatives:
- **Additional bind mount**: the Docker spec currently supports one workspace mount; adding per-skill mounts would complicate cleanup and reconciliation for little benefit.
- **Write skill content into the prompt only**: loses helper files and the runtime's `skill` tool semantics.

### 4. Encrypted per-skill secrets keyed by skill and environment variable

Add:

```sql
skill_secrets(
  skill_name TEXT NOT NULL,
  env_name TEXT NOT NULL,
  ciphertext BLOB NOT NULL,
  nonce BLOB NOT NULL,
  hint TEXT NOT NULL DEFAULT '',
  updated_at TEXT NOT NULL,
  PRIMARY KEY (skill_name, env_name)
)
```

Secrets use the existing `SecretBox` AES-256-GCM implementation. `GET /api/skills` returns only `configured` and a masked hint. `PUT /api/skills/{name}/secrets` accepts:

```json
{ "secrets": { "FIRECRAWL_API_KEY": "fc-..." } }
```

Blank values preserve the stored secret; non-blank values rotate it. A skill is runnable when every `required` environment entry is configured. Missing required secrets fail the turn before container creation with an actionable message naming the skill and Settings.

Alternatives:
- **Plain environment variables only**: no UI, awkward rotation, and easy to leak in process listings.
- **Store secrets in `provider_settings`**: conflates model-provider credentials with skill credentials.

### 5. Firecrawl CLI is installed in the runtime image and authenticated by environment

Add to the runtime image:

```dockerfile
RUN npm install -g firecrawl-cli@1.30.0 --no-audit --no-fund
```

The skill file instructs the agent to use the preinstalled CLI directly:

- `firecrawl search "<query>" --json -o .firecrawl/search.json`
- `firecrawl scrape "<url>" -f markdown -o .firecrawl/page.md`
- `firecrawl scrape "<url>" -Q "<question>"`
- `firecrawl parse ./file.pdf -o .firecrawl/doc.md`
- `firecrawl doctor <job-id>` when a job fails

It explicitly forbids `firecrawl init`, `firecrawl login`, and reinstalling the CLI. `FIRECRAWL_API_KEY` is injected as an environment variable; `HOME=/tmp` is already writable, so any CLI config writes stay ephemeral.

Pin the CLI version so image builds are reproducible. Rebuilding the image is required before the Firecrawl skill can run.

### 6. Update the harness prompt to acknowledge optional skills

The current prompt says the agent has “no external integrations: do not expect MCP servers, skills, browsers, or web fetch.” Replace that with wording that says skills may be available through the `skill` tool, the agent should load a matching skill before using its tools, and site output must still be self-contained because the sandbox blocks network requests.

The runtime base already injects the `<available_skills>` block; no custom prompt rendering is needed.

### 7. API shape

```text
GET  /api/skills
PUT  /api/skills/{name}/secrets
```

`GET /api/skills` returns:

```json
[
  {
    "name": "firecrawl",
    "description": "Search, scrape, and extract web data with Firecrawl.",
    "configured": false,
    "secrets": [
      { "name": "FIRECRAWL_API_KEY", "label": "Firecrawl API key",
        "required": true, "configured": false, "hint": null }
    ]
  }
]
```

Session DTOs add `skills: string[]`. `POST /api/sessions` adds optional `skills`.

### 8. Frontend flow

- **Sessions page**: the New Session control opens a form with an optional title and skill toggles. Each toggle shows the skill description and whether required secrets are configured. Selection is sent with the create request.
- **Session detail**: selected skills appear as read-only badges.
- **Settings**: a Skills section lists skill secret fields (starting with Firecrawl) and saves them through `PUT /api/skills/{name}/secrets`. Secrets are write-only in the UI.

## Risks / Trade-offs

- **Secret reaches the model through the environment** → the prompt and skill instruct the agent never to print it; the container is single-user and already receives the provider key. Environment injection is required for the CLI.
- **Firecrawl CLI version drift** → pin `1.30.0`; document the image rebuild and bump deliberately.
- **Skill copy overwrites agent edits in `.homebase/skills`** → staging is refreshed each turn; agents should copy evidence to `.firecrawl/` or workspace files, not edit skill files.
- **Missing required secret produces a failed turn** → fail before container creation with a message naming the skill and Settings, so no partial run starts.
- **Catalog directory absent in a deployed binary** → default to the repo `skills/` directory and document `HOMEBASE_SKILLS_DIR`; tests create temporary catalogs.
- **Firecrawl CLI writes to a read-only rootfs** → global binaries are baked into the image and `HOME=/tmp` is writable; skill instructions keep caches under `/workspace/.firecrawl`.
- **User said “Firebase” but linked Firecrawl** → implement Firecrawl from the supplied link; note the distinction in docs and keep the catalog generic for a future Firebase skill.

## Migration Plan

1. Add migration `0004_skills.sql` with `sessions.skills` defaulting to `[]` and the `skill_secrets` table.
2. Add the `skills/firecrawl/` catalog files and backend catalog/secret service.
3. Extend session create/list/detail and the orchestrator staging/env injection.
4. Add skill routes and frontend controls.
5. Rebuild the runtime image with the pinned Firecrawl CLI.
6. Existing sessions keep working with no skills. Rollback: the old backend ignores the new column/table; the old image is compatible because it simply does not use the CLI. Secrets remain encrypted and inert.

No destructive data migration is required.
