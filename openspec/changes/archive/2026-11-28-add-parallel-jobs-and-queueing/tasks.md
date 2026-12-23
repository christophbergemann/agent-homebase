## 1. Database and migration

- [x] 1.1 Add a `0003_queue.sql` migration creating `queue_entries` with a unique `run_id`, a non-null `session_id`, `enqueued_at`, and an ordering index, plus singleton `scheduler_state` with `paused`, `max_parallelism`, and `updated_at`.
- [x] 1.2 Implement queue repository operations: insert an entry with a run, list entries joined to runs in FIFO order, assign 1-based positions, find by run or session, delete by run/session, and count waiting entries.
- [x] 1.3 Implement scheduler-state repository operations: load or initialize the singleton row, persist pause/resume, persist `max_parallelism`, and validate bounds against the configured ceiling.
- [x] 1.4 Migrate each existing standalone run into a synthetic one-turn session, preserving the run's prompt, model, timestamps, output, artifacts, and workspace reference; set its turn index to 1.
- [x] 1.5 During migration, cancel any extra queued turn beyond the first per session, remove its queue eligibility, and append an event explaining the cancellation; never leave more than one queued/executing turn per session.
- [x] 1.6 Backfill queue entries for remaining queued runs in `created_at` order, and initialize `scheduler_state` from the existing concurrency environment value with `max_parallelism` defaulting to 2 and `paused` false.
- [x] 1.7 Add repository tests for the migration, FIFO ordering, position calculation, duplicate prevention, cascade deletion, scheduler-state persistence, and repair of orphaned entries.

## 2. Remove standalone runs

- [x] 2.1 Remove `POST /api/runs` and any request/DTO types that allow creating a run without a session; return a clear validation error for legacy clients.
- [x] 2.2 Delete backend standalone creation, workspace preparation, and standalone-only deletion branches so every run is a session turn.
- [x] 2.3 Remove standalone fields, fixtures, and branches from run/session queries, models, and container preparation.
- [x] 2.4 Remove the frontend new-run form, its route links, API client method, hook, and tests; make the Runs page read-only history.
- [x] 2.5 Update run detail/list copy and links to reference sessions as the only creation surface.
- [x] 2.6 Add backend and frontend tests proving standalone creation is rejected or absent and that terminal migrated runs remain inspectable.

## 3. Durable scheduler

- [x] 3.1 Add configuration for the default parallelism (2), the optional ceiling (`HOMEBASE_MAX_PARALLELISM_CEILING`, default 16), and seeding from the existing concurrency setting only when no scheduler row exists.
- [x] 3.2 Implement a scheduler service with a `Notify` wake signal, in-memory slot reservations, and a loop that loads state, counts executing runs, and selects FIFO entries.
- [x] 3.3 Change turn enqueue so the run and queue entry are inserted in one transaction, then wake the scheduler; reject the request when the session already has an active or queued turn.
- [x] 3.4 In each execution task, claim the run transactionally (`queued` to `preparing`, delete its queue entry), then prepare and start the container; release the reservation on every exit path.
- [x] 3.5 Make pause, resume, and settings changes persist first, then wake the scheduler; lowering the limit must not cancel running tasks.
- [x] 3.6 Remove the old per-run semaphore and per-session lock enqueue path so run tasks never acquire their own slot.
- [x] 3.7 Implement queued cancellation and deletion so the entry is removed in the same transaction and positions close up.
- [x] 3.8 Rework restart reconciliation to release stale reservations, adopt live containers, fail interrupted executing runs without requeueing, reload queued entries, and repair missing or orphaned entries.
- [x] 3.9 Emit queue timeline events for enqueue with position, start from queue, pause/resume affecting a run, and queued cancellation.
- [x] 3.10 Add scheduler tests for FIFO starts, default and runtime limits, pause/resume, concurrent sessions, one-turn-per-session, cancel-while-queued, crash-after-claim failure, and restart recovery.

## 4. Backend API

- [x] 4.1 Add queue DTOs for paused state, max parallelism, running count, available slots, queued entries with positions and run summaries, and running run summaries.
- [x] 4.2 Add `GET /api/queue` returning the current queue state in FIFO order.
- [x] 4.3 Add `PUT /api/queue/settings`, `POST /api/queue/pause`, and `POST /api/queue/resume` with validation, persistence, and scheduler wake-up.
- [x] 4.4 Add optional `queuePosition` and enqueue metadata to run and session detail responses, computed at read time.
- [x] 4.5 Make session turn append return a conflict when the session is busy and create no run or queue entry.
- [x] 4.6 Preserve cancellation through the existing run endpoint for queued and active runs, and ensure session deletion guards still reject busy sessions.
- [x] 4.7 Add route tests for queue status, settings validation, pause/resume, busy-session rejection, queued cancellation, positions, and not-found handling.

## 5. Frontend

- [x] 5.1 Add queue types, API client methods, and hooks for status polling, settings, pause/resume, and cancellation.
- [x] 5.2 Add a Queue page and navigation entry with paused/running/queued counts and active slot information.
- [x] 5.3 Add pause/resume, parallelism input, and queued-cancel controls with validation and error feedback.
- [x] 5.4 Render queued entries in position order with prompt preview, session/turn links, and enqueue time; render running entries with status and links.
- [x] 5.5 Poll the queue quickly while active and slowly when idle, and refresh run/session data when a start or completion is observed.
- [x] 5.6 Disable the session composer while a turn is active or queued, show the queue position, and explain that the user must wait for the current turn.
- [x] 5.7 Remove the new-run form from the Runs page and update empty states to point at Sessions.
- [x] 5.8 Add frontend tests for the Queue page, controls, polling transitions, composer guarding, and read-only Runs page.

## 6. Verification

- [x] 6.1 Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and the full backend test suite.
- [x] 6.2 Run frontend lint, typecheck, tests, and the production build.
- [x] 6.3 Manually verify FIFO start order, parallel execution across sessions, runtime limit changes, pause/resume persistence across restart, and queued cancellation.
- [x] 6.4 Manually verify a busy session rejects a second turn with no queued work created, and that migrated standalone runs remain inspectable.
- [x] 6.5 Verify a backend crash after claim marks the run failed and does not requeue it.
- [x] 6.6 Run `openspec validate add-parallel-jobs-and-queueing --strict` and resolve any spec drift.

## 7. Documentation

- [x] 7.1 Update `docs/setup.md` with queue state, default parallelism, ceiling configuration, pause/resume semantics, and restart behavior.
- [x] 7.2 Update the README to describe sessions as the only creation surface and the Queue page as the scheduling control surface.
- [x] 7.3 Document the one-way standalone-to-session migration, the need for a database backup before upgrading, and the rollback expectations.
- [x] 7.4 Document that one turn per session is enforced, that running jobs continue while paused, and that claimed runs are failed rather than retried.
