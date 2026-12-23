## Context

Agent Homebase currently treats every prompt as an isolated run: a fresh container, a fresh runtime session, and no memory of prior prompts. Run directories (`data/runs/<id>/workspace`) are disposable and the output contract is per-run. The completed `add-static-site-output` change makes each run capture a static site, but it does not change the one-shot lifecycle.

The new requirement is an ongoing conversation per task: users send follow-up messages, the agent remembers earlier turns, and the files it created remain available. The isolation promise must remain: no container is kept alive between turns.

Constraints:

- One SQLite database, local single user, loopback API, no authentication.
- `@playspawn-games/agent-runtime-base` exposes `SessionService.restoreState()` and `exportState()`; exported state is bounded (default ~15 MB) and must be treated as opaque versioned JSON.
- The existing orchestration guarantees (non-root containers, resource limits, logs, timeouts, cancellation, reconciliation, site serving, artifact capture) should continue to apply per turn.
- Existing one-shot runs and their pages must keep working.

## Goals / Non-Goals

**Goals:**

- Add persistent sessions with an ordered conversation of turns.
- Persist the agent transcript/state and workspace between turns.
- Run every turn in a fresh container, then stop and remove it.
- Restore prior state before a turn and export updated state after a successful turn.
- Serialize turns within a session; allow sessions to run in parallel up to the global limit.
- Provide session and turn APIs plus a console conversation view.
- Keep standalone runs working and make the schema migration additive.

**Non-Goals:**

- Keeping a container alive between turns, or reusing containers.
- Token streaming or live partial assistant messages.
- Branching, editing, or regenerating earlier turns.
- Cross-session memory or multi-user session sharing.
- Provider/tool changes; the runtime's existing tools and model wiring stay the same.
- Automatic workspace quotas or garbage collection beyond session deletion.
- Encryption of session state at rest in v1; the local data directory is the trust boundary.

## Decisions

### 1. Session is a first-class entity; a turn is an existing run

Add a `sessions` table and nullable `session_id` + `turn_index` columns on `runs`. A session turn is still a `Run`, so it reuses the existing status machine, cancellation, logging, capture, site serving, and reconciliation. Standalone runs have `session_id = NULL`.

Session fields: id (UUID), title, workspace path, state path, created/updated timestamps. Turn order is assigned under a transaction as `max(turn_index) + 1`.

Alternatives:
- **Separate `turns` table**: duplicates run lifecycle/orchestration; unnecessary.
- **One run per session with repeated messages**: loses per-turn status, cancellation, output, and logs.

### 2. Persistent workspace and per-turn output inside it

Session layout:

```text
data/sessions/<session-id>/
  workspace/                         # mounted at /workspace on every turn
    .homebase/
      turns/<run-id>/
        input.json                   # prompt, model, session/turn metadata
        state.json                   # copy of the previous session state
        state-out.json               # updated state exported by the harness
        output/                      # captured per-turn site/text artifacts
  state.json                         # authoritative state after the last successful turn
  logs/<run-id>.txt                  # per-turn container logs
```

The session workspace is mounted as `/workspace`; per-turn output lives inside it. This avoids nested host mounts (which are awkward on Windows) and lets the existing capture/site code work by pointing `run.output_path` at the turn's `output/` subdirectory. The agent can see its own `.homebase` turn files; no other session is mounted. Each turn's `output/` is retained independently: a later turn does not overwrite an earlier turn's site or artifacts.

Alternatives:
- **Copy workspace in/out per turn**: duplicates large workspaces and risks divergent copies.
- **Separate output bind mount inside workspace**: nested bind mounts add Windows/Docker complexity for little gain.

### 3. State transport: copy in before the turn, validate and promote after

Before container start, the backend copies `data/sessions/<sid>/state.json` to the turn's `.homebase/state.json` (or writes an empty placeholder for the first turn). The harness:

1. Creates a runtime session with the session workspace as cwd.
2. If the state file exists and is non-empty, calls `restoreState(sessionId, state)`.
3. Sends the new prompt.
4. Exports the updated state atomically to `state-out.json`.

After the container exits, the backend reads `state-out.json`, validates it as a JSON object with a supported version and a configurable size cap, then atomically replaces `data/sessions/<sid>/state.json`. If validation or persistence fails, the turn is finalized as `failed` (the output/site may still be captured and viewable) so the next turn cannot silently resume stale context. There is no separate “succeeded with warning” status in v1. The previous state file remains untouched until a valid replacement is promoted.

State files are stored unencrypted under `data/sessions/<sid>/state.json` in v1. The data directory is gitignored, no API serves raw state, and the app remains local single-user; encryption can be added later without changing this transport.

Alternatives:
- **Pass state through environment variables**: state can be megabytes and would leak into process/config listings.
- **Mount the session state file read-write**: lets the agent overwrite authoritative state directly and complicates atomic replacement.
- **Store state in SQLite**: bloats WAL/rows for large opaque JSON; the file plus a DB pointer is simpler.

### 4. Per-session serialization with queued turns

Each session gets an in-process `Arc<tokio::sync::Mutex<()>>`. A turn task acquires its session lock, then the global container semaphore, then executes. Multiple turns may be queued for a session (e.g. the user sends while one is running); they execute in creation order because Tokio's mutex is fair. Different sessions can execute in parallel up to `HOMEBASE_MAX_CONCURRENT_RUNS`.

This preserves one *executing* turn per session while still allowing queued follow-ups. On restart the lock map is rebuilt and queued session turns are re-enqueued; reconciliation adopts or fails active containers as before.

Alternatives:
- **Reject a new turn while one is active**: simpler, but the proposal explicitly allows queued turns.
- **Unique partial index on active statuses**: would forbid queued turns; the in-process lock is the serialization point, while the DB remains the durable source of turn order.

### 5. API shape

| Method | Path | Purpose |
| --- | --- | --- |
| `POST` | `/api/sessions` | Create a session (`title` optional) |
| `GET` | `/api/sessions` | List sessions with turn counts and last activity |
| `GET` | `/api/sessions/:id` | Session detail with ordered turns |
| `DELETE` | `/api/sessions/:id` | Delete a session with no active/queued turns |
| `POST` | `/api/sessions/:id/turns` | Append a turn (`prompt`, optional `model`) |
| `GET` | `/api/runs/:id` | Existing turn detail; DTO gains optional session/turn fields |

Turn deletion uses the existing run deletion endpoint for terminal turns; it removes the turn's output/log/input directory but **not** the session workspace or state. Session deletion removes the session directory and all turn rows. Standalone run behavior is unchanged. The deletion semantics are defined now; exposing turn deletion as a session-UI action can be added later.

The first prompt auto-titles the session (truncated) when no title was supplied. Renaming is a later enhancement; the schema and API leave room for it without migration.

### 6. Frontend conversation view

The main output is the agent's generated website or data, not a chat message, so the session view is output-first:

- **Sessions list**: title, turn count, last activity, active/queued indicator.
- **Session detail**: defaults to the **latest turn**. The latest turn's sandboxed site (or data/text output) is the primary panel; the prompt, status, timing, and artifact links are secondary. Older turns are available through a compact history selector or links, but are the exceptional view.
- **Turn view**: reused from the existing run detail for a focused, full-page view.
- **Composer**: appends a turn and remains enabled while a turn runs because turns queue; it shows the queued count.
- **Runs page** continues to show all runs, including session turns, with a session badge.
- **Titles**: auto-derived from the first prompt in v1; rename UI is deferred.

Polling follows the existing pattern: fast while any turn is active, slower when idle.

Alternatives:
- **Chat-first transcript**: buries the generated site/data, which is the actual result.
- **Show all turns equally**: makes the latest result hard to find; older turns are better as history.
- **Reuse run detail as the only conversation UI**: no ordered history or composer.
- **Client-side local history**: loses state on reload and conflicts with server-side turn ordering.

### 7. Container configuration and lifecycle

The container spec is unchanged except for paths/environment:

- Workspace mount: `data/sessions/<sid>/workspace` → `/workspace`.
- `HOMEBASE_INPUT_PATH=/workspace/.homebase/turns/<run-id>/input.json`
- `HOMEBASE_STATE_PATH=/workspace/.homebase/turns/<run-id>/state.json`
- `HOMEBASE_STATE_OUT=/workspace/.homebase/turns/<run-id>/state-out.json`
- `HOMEBASE_OUTPUT_DIR=/workspace/.homebase/turns/<run-id>/output`

The container is still non-root, read-only rootfs with `/tmp` tmpfs, resource-limited, no ports, no host socket, and stopped/removed after each turn. The host-side state promotion happens only after exit. Session state is not mounted as an authoritative file, so the container cannot corrupt other sessions; it can modify its own turn copy, which is validated and promoted by the backend.

### 8. Deletion and cleanup

- Deleting a terminal turn removes its `.homebase/turns/<run-id>` directory, output, log, and DB rows, but leaves the session workspace/state intact.
- Deleting a session requires no queued/active turn; it removes `data/sessions/<sid>` and all associated run rows/artifacts in one transaction/cleanup sequence.
- `data/sessions` is ignored by git like `data/`; no site route can serve session state because only per-turn `output/` paths are captured/served.

### 9. Retention, quotas, and encryption choices for v1

- **Per-turn output is retained**: each turn keeps its own site/text output under `.homebase/turns/<run-id>/output`; the session view defaults to the latest turn, with older turns available as history.
- **Session state is unencrypted** on local disk for v1. Provider credentials remain encrypted; session transcripts are not.
- **No automatic quota or turn cap** in v1. Session deletion and manual cleanup are the policy; the design leaves room to add quotas once real usage shows they are needed. This also avoids blocking long-running conversations prematurely.

Alternatives:
- **Keep only the latest output**: loses turn-specific results and complicates comparing attempts.
- **Encrypt state now**: adds key rotation and recovery work before the threat model requires it.
- **Hard turn/workspace limits now**: guesses at limits without usage data.

## Risks / Trade-offs

- **State corruption or oversized transcripts** → validate JSON/version/size, atomic replace, keep previous state, fail the turn if promotion fails.
- **Agent tampering with its turn state copy** → the copy is per-turn and validated; the authoritative session file is replaced only by the backend. The agent already controls its own conversation output.
- **Workspace growth across many turns** → session deletion and manual cleanup are the v1 policy; a quota/retention policy is future work.
- **Per-turn container startup latency** → accepted for isolation and guaranteed cleanup; no container reuse.
- **Queued turns from a stale UI** → session lock preserves order; turn index and creation time make ordering auditable.
- **Backend crash after container exit before state promotion** → turn may be failed/interrupted and state may lag; reconciliation should detect leftover `state-out.json` and report it rather than silently promoting unvalidated state. Accepted risk with explicit error.
- **Session state is unencrypted at rest** → the data directory is local and gitignored, no API serves raw state, and the app remains single-user; encryption is deferred until auth, multi-user access, or shared-host use makes the threat model require it.
- **Existing run deletion assumptions** → run cleanup must not delete the session workspace; tests must cover standalone vs session turns.
- **Site/output paths move inside the session workspace** → existing site route canonical checks still work; tests must confirm per-turn outputs do not include earlier turns.

## Migration Plan

1. Add an additive migration: create `sessions`, add nullable `session_id`/`turn_index` to `runs`, and create session/turn indexes. No existing rows are rewritten.
2. Extend the harness input/output contract and state restore/export; rebuild the runtime image.
3. Add backend session/turn services, routes, locks, and container path changes; deploy backend and image together.
4. Add the sessions UI and turn links; existing run pages remain functional.
5. Verify a two-turn session: first turn creates a file/site, second turn references it; confirm the second container is new and the first is removed; confirm state promotion and session deletion.
6. Rollback: stop the backend, redeploy the previous backend/image pair. Existing standalone runs remain readable; any session data created after the change is inert if the old code is restored. No destructive migration to roll back.

## Open Questions

No blocking decisions remain for v1. Deliberately deferred:

- Session rename UI/action (auto-title only for now).
- Turn deletion as a session-UI action (API deletion semantics are defined now).
- Workspace/state quotas or turn caps.
- Encryption of session state at rest.
