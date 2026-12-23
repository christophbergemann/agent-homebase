## 1. Database and domain model

- [x] 1.1 Add an additive migration creating `sessions` and nullable `session_id`/`turn_index` columns on `runs`, with indexes for session turn order and run filtering.
- [x] 1.2 Add session row/DTO models and extend run models/DTOs with optional session and turn identifiers.
- [x] 1.3 Add config/helpers for session directory, workspace, state file, per-turn directory, input, state, state-out, output, and log paths.
- [x] 1.4 Implement session repository operations: create, get, list with turn counts/last activity, update title, and delete.
- [x] 1.5 Implement session-turn queries: insert with the next turn index in a transaction, list by session in index order, and identify the latest turn.
- [x] 1.6 Add repository helpers for active/queued turn counts and session eligibility for deletion.
- [x] 1.7 Add deletion helpers for standalone runs, session turns (turn data only), and full sessions (workspace/state/turns/artifacts).
- [x] 1.8 Add repository tests for migrations, turn ordering, session listing, and deletion scopes.

## 2. Session state and services

- [x] 2.1 Implement a session state store that validates JSON version/size, copies prior state into a turn, and atomically promotes `state-out.json` after a successful turn.
- [x] 2.2 Add state-store tests for round-trip, malformed/oversized state, atomic replacement, and preserving the previous state on failure.
- [x] 2.3 Implement an in-process per-session lock registry with fair async locks.
- [x] 2.4 Implement session creation with optional title and bounded auto-title from the first prompt.
- [x] 2.5 Implement turn append: validate prompt/provider/session, assign the next turn index, persist a queued run, and enqueue it.
- [x] 2.6 Implement session list/detail services with turn summaries, latest-turn identification, active indicators, and not-found handling.
- [x] 2.7 Implement session deletion guards and cascade cleanup tests, including rejecting active/queued sessions.

## 3. Orchestrator and container execution

- [x] 3.1 Make enqueue session-aware: acquire the session lock before the global container permit and release both after the turn.
- [x] 3.2 Prepare the persistent session workspace and per-turn directory, writing `input.json` with session/turn metadata and copying prior state.
- [x] 3.3 Update container spec paths/environment to mount the session workspace and use per-turn input/state/output paths.
- [x] 3.4 Point capture at the per-turn `output/` inside the session workspace and confirm site/artifact serving still works.
- [x] 3.5 Promote exported state after container exit; finalize the turn as `failed` on invalid/oversized state while leaving prior state intact.
- [x] 3.6 Preserve session workspace/state during container cleanup and turn deletion; remove only per-turn data.
- [x] 3.7 Resume queued session turns in turn-index order during restart reconciliation and adopt/fail active containers.
- [x] 3.8 Detect leftover `state-out.json` during reconciliation and report/handle it without silently promoting unvalidated state.
- [x] 3.9 Add fake-Docker tests for a successful turn, queued serialization, state promotion failure, turn deletion, and session cleanup.
- [x] 3.10 Run backend unit tests and verify existing standalone orchestration tests still pass.

## 4. Runtime harness

- [x] 4.1 Extend the input schema with session ID and turn index while keeping standalone input valid.
- [x] 4.2 Read and validate `HOMEBASE_STATE_PATH`; treat absent/empty state as a first turn and reject malformed/oversized state.
- [x] 4.3 Restore prior state into the runtime session before sending the new prompt.
- [x] 4.4 Export the updated state atomically to `HOMEBASE_STATE_OUT` after a successful loop.
- [x] 4.5 Ensure per-turn `HOMEBASE_OUTPUT_DIR` works with the existing site/response fallback.
- [x] 4.6 Fail the turn with a non-zero exit when state restore/export fails, without writing a replacement state.
- [x] 4.7 Add harness tests for first-turn/no-state, restore, export, invalid state, and standalone compatibility.
- [x] 4.8 Run a host-level two-turn round trip against the mock provider and confirm state is restored/exported.

## 5. Backend API

- [x] 5.1 Add session routes: create, list, detail, and delete with the specified response shapes.
- [x] 5.2 Add `POST /sessions/:id/turns` for appending a prompt/model turn and returning the queued run.
- [x] 5.3 Allow run creation to reference a session and add `sessionId` filtering to run listing.
- [x] 5.4 Extend run detail/list DTOs with session and turn identifiers without breaking standalone clients.
- [x] 5.5 Update run deletion so session turns remove only turn data while standalone runs retain their existing cleanup.
- [x] 5.6 Enforce session deletion guards and cleanup through the API.
- [x] 5.7 Add route tests for session CRUD, turn append, filters, deletion, conflicts, and not-found cases.
- [x] 5.8 Manually exercise the session/turn API with `curl` against a local backend.

## 6. Frontend session UI

- [x] 6.1 Add session/turn types and typed API client methods/hooks.
- [x] 6.2 Add a Sessions page and navigation entry with title, turn count, activity, and active indicator.
- [x] 6.3 Add new-session creation and display the auto-title after the first turn.
- [x] 6.4 Build the session detail view around the latest turn's site/data output, with prompt/status/artifact details.
- [x] 6.5 Add a compact history selector for older turns, with the latest turn as the default.
- [x] 6.6 Add a composer that appends turns, shows queued state/count, and disables only for invalid input.
- [x] 6.7 Add session deletion with the active/queued guard feedback.
- [x] 6.8 Add polling that refreshes sessions and latest-turn output while turns are active.
- [x] 6.9 Add frontend tests for session list, detail/latest output, history selection, composer, and deletion states.
- [x] 6.10 Run frontend lint, typecheck, tests, and production build.

## 7. Integration and verification

- [x] 7.1 Create a two-turn mock scenario: the first turn writes a file/site and the second turn references it.
- [x] 7.2 Verify the second turn's response demonstrates restored conversation/workspace state.
- [x] 7.3 Verify each turn creates a new container and the previous container is removed.
- [x] 7.4 Verify the session workspace persists while each turn has distinct per-turn output.
- [x] 7.5 Verify queued turns for one session execute in order and different sessions can run concurrently.
- [x] 7.6 Verify existing standalone runs and site output still work after the migration.
- [x] 7.7 Verify session deletion removes workspace/state and turn deletion preserves them.
- [x] 7.8 Run the full test suite, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, frontend build, and `openspec validate --strict`.

## 8. Documentation and release checks

- [x] 8.1 Update `docs/setup.md` with session/workspace/state layout, turn lifecycle, queueing, deletion, and failure semantics.
- [x] 8.2 Update the README with persistent sessions and the latest-turn output model.
- [x] 8.3 Document the backend/runtime image upgrade requirement, rollback procedure, and the need to sync `add-static-site-output` first.
- [x] 8.4 Scan the repository and runtime image for tokens/secrets and confirm session state is not served publicly.
- [x] 8.5 Complete the manual acceptance checklist for multi-turn continuity, container teardown, per-turn output, and deletion.
