## Context

The backend currently starts runs by spawning a Tokio task per run; each task acquires an in-process semaphore (`HOMEBASE_MAX_CONCURRENT_RUNS`, default 2) and, for session turns, a per-session lock. Queue order is whatever order tasks happen to acquire the semaphore, queue state is not durable, positions are invisible, the limit cannot change without a restart, and there is no pause control. Session turns are already serialized so only one turn mutates a session's transcript/workspace at a time.

The system now needs explicit scheduling: visible positions, durable queued work, runtime-adjustable parallelism, pause/resume, and strict one-turn-at-a-time behavior per session. Containers must still be one-per-run/turn and disposed after completion. All work is session-based; the standalone run creation path is removed.

## Goals / Non-Goals

**Goals:**

- A single durable queue for session turns.
- Configurable global parallelism at runtime; queue pause/resume.
- Visible queue order/positions and running jobs.
- Strictly one queued/executing turn per session; appending a turn while the session is busy is rejected.
- Remove standalone run creation/API/UI and migrate existing standalone runs into one-turn sessions.
- Preserve queue across backend restarts.
- Keep session turns serialized to protect state.
- Keep hardened per-container execution, cancellation, deletion, capture, and site behavior unchanged.

**Non-Goals:**

- Multi-host or distributed scheduling.
- Preempting/stopping running jobs to honor a lower limit or a new priority.
- User-defined priorities, arbitrary reordering, or per-job pause.
- GPU/accelerator-aware scheduling.
- Changing session state semantics or making turns within one session parallel.
- Queue history analytics beyond current entries/events.

## Decisions

### 1. Queue state is durable in SQLite, separate from run status

Add:

```sql
queue_entries(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  run_id TEXT NOT NULL UNIQUE,
  session_id TEXT NOT NULL,
  enqueued_at TEXT NOT NULL
)
scheduler_state(
  id INTEGER PRIMARY KEY CHECK (id = 1),
  paused INTEGER NOT NULL DEFAULT 0,
  max_parallelism INTEGER NOT NULL,
  updated_at TEXT NOT NULL
)
```

A queue entry exists only while a run is waiting to start. It is inserted in the same transaction as the run, removed when the run transitions out of `queued` (start/cancel), and backfilled for pre-existing queued runs ordered by creation time. The scheduler state is a singleton row; it persists pause and parallelism across restarts.

Alternatives:
- **Add queue fields to `runs`**: avoids a table but mixes scheduling state with lifecycle and makes queue deletion/order queries less clear.
- **In-memory queue only**: loses work and ordering on restart and cannot drive a durable queue UI.

### 2. One scheduler task owns slot decisions

Replace the per-run semaphore/spawn path with a single scheduler loop:

1. Load scheduler state (`paused`, `max_parallelism`) and count runs in executing statuses (`preparing`, `starting`, `running`, `cancelling`).
2. Subtract in-memory reservations for tasks already spawned but not yet started.
3. If not paused and slots are available, select queue entries and spawn one execution task per selected entry.
4. Execution tasks notify the scheduler when they finish (success, failure, cancellation, or early exit); the scheduler releases the reservation and repeats.
5. A `Notify` wakes the scheduler on enqueue, completion, settings change, pause/resume, and restart reconciliation; a periodic tick is a safety net.

The scheduler is the single source of truth for start order. Run tasks do not acquire a semaphore or session lock themselves.

Alternatives:
- **Keep per-run tasks and semaphore**: positions/ordering would still be incidental; runtime limit changes are hard.
- **One scheduler task per slot**: duplicate ordering logic and races.

### 3. Claims happen in the execution task, not the scheduler

The scheduler only reserves a slot and spawns a task. The task atomically claims the run:

```text
BEGIN
  UPDATE runs SET status = 'preparing'
   WHERE id = ? AND status = 'queued'
  DELETE FROM queue_entries WHERE run_id = ?
COMMIT
```

If the claim fails (run cancelled, already claimed, deleted), the task exits and immediately releases its reservation. If the claim succeeds, the task continues through preparation/start/run. This keeps the durable queue entry until execution actually begins, so a crash before the claim leaves the run queued and recoverable. A crash after the claim leaves an active run with no container; reconciliation marks it `failed`. It is never requeued, because the prompt may already have produced side effects and silent retries are unsafe.

Alternatives:
- **Delete the entry in the scheduler before spawning**: a crash between delete and claim loses the queued run.
- **Mark claimed in the queue table**: extra state and recovery logic for little gain.

### 4. FIFO queue with at most one turn per session

A session with an active or queued turn rejects new turns rather than queueing them. The queue therefore holds at most one turn per session, so scheduling is simple:

- Every queue entry has a non-null `session_id`.
- Order entries by `enqueued_at`, then `queue_entries.id`.
- Assign 1-based positions in that order.
- Start the first entries up to the available slot count.
- The scheduler still checks that a turn's session has no executing run before starting it as a safety net.

There is no standalone bucket. Existing standalone runs are converted into one-turn sessions during migration. Pre-existing extra queued turns are cancelled during migration rather than carried forward; no session may have more than one queued/executing turn after migration.

Alternatives:
- **Keep a legacy standalone path**: rejected; all work is session-based going forward.
- **Per-session turn queueing**: rejected because a queued follow-up cannot start until the running turn finishes anyway, and it complicates positions and state correctness.
- **Bucket-based scheduling**: unnecessary once a session can have only one queued/executing turn; FIFO already prevents a session from monopolizing the queue.

### 5. Runtime settings: parallelism and pause

`GET /api/queue` returns the queue state; `PUT /api/queue/settings` updates `max_parallelism`; `POST /api/queue/pause` and `/resume` toggle `paused`. Changes are persisted and wake the scheduler.

- **Lowering the limit never preempts running jobs**; the scheduler simply waits until the executing count falls below the new limit.
- **Pausing stops new starts only**; running jobs continue and slots free normally.
- The environment variable seeds the initial parallelism when no scheduler row exists. After that, the persisted value is authoritative; environment changes do not silently override an operator setting. The default `max_parallelism` is **2**.
- `max_parallelism` is editable at runtime and must be at least 1. An optional `HOMEBASE_MAX_PARALLELISM_CEILING` setting (itself configurable, default 16) bounds accidental overcommit; the ceiling is configuration, not a hard-coded constant.

Alternatives:
- **Env-only concurrency**: requires a restart and has no queue UI.
- **Pausing also stops running jobs**: surprising and destructive; pause should be a drain control.

### 6. Queue API shape

```text
GET  /api/queue
PUT  /api/queue/settings       { maxParallelism }
POST /api/queue/pause
POST /api/queue/resume
```

`GET /api/queue` returns:

```json
{
  "paused": false,
  "maxParallelism": 2,
  "runningCount": 1,
  "slotsAvailable": 1,
  "queued": [
    { "run": { "...RunSummaryDto" }, "position": 1, "sessionId": "...",
      "enqueuedAt": "..." }
  ],
  "running": [ { "...RunSummaryDto" } ]
}
```

Run/session DTOs gain an optional `queuePosition` computed at read time rather than stored. Queued cancellation continues through the existing run/session cancel endpoint and deletes the queue entry. Queue events are appended to the run timeline (`Queued at position N`, `Queue paused`, `Started from queue`).

### 7. Session and run integration

- Session turn append rejects the request when the session has any active or queued turn. It inserts the run and its queue entry only when the session is idle, then notifies the scheduler.
- There is no standalone run creation endpoint or UI. All new runs are created through a session turn.
- The scheduler still checks that a turn's session has no executing run before starting it as a safety net.
- Session cancellation/deletion follows existing guards; cancelling a queued turn removes its queue entry.
- Restart reconciliation clears stale in-memory reservations, adopts live containers, fails orphaned executing runs, and reloads queue entries. Paused state is preserved.

### 8. Frontend queue view

Add a **Queue** route/nav entry:

- Summary: paused/running/queued counts, active slots, max parallelism.
- Controls: pause/resume, max-parallelism number input, queued cancel.
- Queued list: position, prompt preview, session link/turn number, enqueued time.
- Running list: status, container/start time, links to run/session.
- Poll every 1s while anything is active; slower when idle.
- Session detail shows the queue position for a waiting turn and disables the composer while the session has an active/queued turn, with a clear “wait for the current turn” message.
- The Runs page becomes read-only history; its new-run form is removed. Sessions are the only creation surface.
- The existing session and run detail pages otherwise remain.

### 9. Container execution remains per-run/turn

Each scheduler start ultimately creates the same hardened container as today (non-root, read-only root, resource limits, no ports), and each finishes with stop/remove. Parallelism only changes how many of those containers exist at once. The scheduler checks the global slot count, not per-container CPU fractions; per-container limits are the host protection. If a host needs admission control based on remaining memory/CPU, that is a future extension.

## Risks / Trade-offs

- **Queue/scheduler state divergence** → all enqueue/claim/cancel operations happen in SQLite transactions; a startup reconciliation rewrites missing/extra entries.
- **Crash after claim** → the run becomes an interrupted active run and is failed by existing reconciliation; the queue entry is already gone. Accepted for v1; a future change can requeue claimed `preparing` runs.
- **Lowering parallelism does not speed up** → documented; running jobs finish naturally.
- **Pause is not a hard stop** → running jobs continue; only new starts stop.
- **No in-session turn queueing** → users must wait for the current turn to finish before sending another; this is intentional and keeps state and queue positions unambiguous.
- **Migration of standalone runs** → existing standalone runs become one-turn sessions with a synthetic session title; their run snapshots and site output remain visible. Extra queued turns beyond the first per session are cancelled with an event, so no user work is silently executed out of order.
- **Single scheduler task throughput** → adequate for a local single-user queue; DB work is small and serialized.
- **Queue entries for deleted runs** → deletion removes the entry in the same transaction; reconciliation removes orphans.
- **Concurrency upper bound** → validated and configurable; too high can starve the host, so defaults stay conservative.

## Migration Plan

1. Add migration: create `queue_entries` and `scheduler_state`; convert every standalone run into a one-turn session (or attach it to an existing synthetic session per run) and rewrite its `session_id`/turn number; cancel any extra queued turn per session and append a `cancelled by queue migration` event. Then backfill queue entries for remaining queued runs ordered by `created_at`.
2. Remove the standalone run creation endpoint, request/DTO fields, backend creation path, and frontend new-run form. Runs APIs remain read-only history.
3. Initialise `scheduler_state` on backend startup from `HOMEBASE_MAX_CONCURRENT_RUNS` when absent; default paused = false and `max_parallelism` = 2.
4. Replace the orchestrator's per-run spawn/semaphore path with the scheduler, queue-entry insertion, claim transaction, and completion notifications.
5. Add queue APIs and run/session queue metadata; extend existing run/session APIs with queue positions and rejection of busy sessions.
6. Add the Queue UI and queue links/positions in run/session views.
7. Test parallel starts, one-turn-per-session enforcement, pause/resume, runtime limit changes, queued cancellation, restart persistence, standalone-session migration, extra-queued-turn cancellation, and orphan reconciliation.
8. Rollback: stop the backend and restore the previous backend/frontend. Queue tables are inert to the old code; queued runs remain `queued` and the old semaphore path resumes them. The data migration that rewrites standalone runs is one-way; take a database backup before upgrading.

No runtime image change is required.

## Open Questions

No blocking decisions remain for v1.

- Should the parallelism ceiling be user-visible and configurable in the UI, or remain an environment-level safety bound? The current design exposes it through configuration only; the operator sets `HOMEBASE_MAX_PARALLELISM_CEILING` (default 16).
