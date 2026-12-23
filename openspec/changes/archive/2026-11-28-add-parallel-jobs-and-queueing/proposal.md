## Why

The system already starts up to a configured number of containers, but scheduling is implicit in process memory: there is no visible queue, no way to change parallelism without restarting, no explicit order guarantee, and no operator control when work backs up. Users need to see why work is waiting, run independent sessions in parallel, and pause or tune the queue without losing durable work.

## What Changes

- **BREAKING** Remove standalone run creation and its API/UI. All new work MUST be created as a session turn; the Runs page becomes a history view instead of a launch surface. Existing standalone runs are migrated into one-turn sessions so their records/output remain visible.
- Introduce a single durable **run queue** for session turns, persisted in SQLite so queued work survives restarts.
- Make global parallelism configurable at runtime (API + UI) instead of environment-only, with a default of 2; the scheduler starts containers as slots free.
- Add queue visibility: FIFO positions, waiting counts, active slots, and per-turn queue metadata in list and detail responses.
- Add operator controls: pause/resume dequeuing, cancel queued work, and change the parallelism limit. Running jobs continue when the queue is paused; pause persists across restarts.
- Enforce strictly one turn at a time per session: appending a turn while the session has an active or queued turn is rejected, not queued. The queue holds at most one turn per session, so it can simply be FIFO.
- Keep sessions serialized internally; "parallel jobs" means different sessions executing concurrently, not two turns mutating one session state.
- Preserve the existing turn lifecycle, cancellation, deletion, capture, and restart reconciliation. The queue becomes the source of truth for what starts next.
- Out of scope for v1: distributed/multi-host queues, preemption of running containers, user-defined priorities, arbitrary reordering, and per-job pause.

## Capabilities

### New Capabilities

- `run-queue`: Durable queueing and scheduling for session turns, including FIFO positions, configurable parallelism, pause/resume, queued cancellation, persistence, and queue status APIs.

### Modified Capabilities

- `agent-runs`: **BREAKING** runs are created only as session turns; the standalone creation surface is removed. Run listing/inspection remain as global history and expose optional queue metadata.
- `agent-sessions`: A new turn is rejected while the session has an active or queued turn; there is no per-session turn queue. The queue exposes the waiting turn's position.
- `container-execution`: Parallel container slots and resource-aware scheduling become explicit, with queued containers starting only when the scheduler grants a slot.

## Impact

- **SQLite**: queue metadata/order and scheduler state; additive columns but a deliberate data migration. Existing standalone runs are converted into one-turn sessions. Any pre-existing extra queued turns under the removed turn-queueing behavior are cancelled with an event rather than carried forward.
- **Backend**: remove `POST /api/runs` and standalone creation code; replace the ad-hoc enqueue/semaphore path with a durable scheduler; add queue APIs (status, pause/resume, concurrency, cancel queued); emit queue events; extend restart reconciliation.
- **Scheduler policy**: strict FIFO by enqueue time; at most one queued/executing turn per session; global parallelism limit; resource guard before container start.
- **Frontend**: remove the new-run form from the Runs page; Runs becomes read-only history. Add the Queue page and controls. The session composer is disabled while a turn is active.
- **Container execution**: multiple containers may run concurrently up to the limit; each still uses the existing hardened per-turn spec and is removed when finished.
- **Tests/docs**: standalone-removal migration tests, FIFO/parallelism, pause/resume, restart persistence, queued cancellation, one-turn-per-session enforcement, queue positions, and setup/troubleshooting docs.
- No external services or dependencies; this remains a single-host, single-user queue.
