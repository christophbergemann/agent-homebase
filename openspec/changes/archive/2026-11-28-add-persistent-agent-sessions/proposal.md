## Why

Every prompt currently starts a fresh agent with no memory of earlier work, so follow-up requests require restating context and the agent cannot refine its own result. Users need an ongoing conversation per task while preserving the isolation guarantee that each turn runs in a disposable container.

## What Changes

- Introduce **persistent sessions**: a named conversation containing an ordered sequence of turns, a persistent workspace, and a stored agent transcript/state snapshot.
- A user message creates a new **turn** (a run within the session). The backend starts a fresh container for that turn, restores the previous state into it, sends the message, captures the new output and updated state, then stops and removes the container. No container stays alive between turns.
- Persist the session workspace (files the agent created) and the runtime transcript/state on the host so the next turn can resume without replaying the whole conversation manually.
- Add APIs and UI to create, list, inspect, and delete sessions; show the conversation history; send follow-up messages; and view each turn's status and output.
- Enforce one active turn per session; turns beyond that wait as queued, while the existing global container concurrency limit still applies.
- Keep standalone one-shot runs working. A session turn is an additive run type with a session reference and turn index.
- Deleting a session requires no active turn and removes its workspace and stored state alongside its turn records.
- Bounded state: stored transcripts use the runtime's existing size limits; session state is internal data and is never served as static site content.
- Out of scope: long-lived containers, live token streaming, branching/editing history, cross-session memory, and multi-user access. Containers remain per-turn and disposable.

## Capabilities

### New Capabilities

- `agent-sessions`: Create, list, inspect, and delete persistent sessions; maintain ordered turns, a durable workspace, and a resumable agent transcript/state; expose session activity and enforce one active turn per session.

### Modified Capabilities

- `agent-runs`: A run can belong to a session as an ordered turn; creation, listing, inspection, lifecycle, cancellation, deletion, and concurrency must account for session context while standalone runs remain valid.
- `container-execution`: Containers are created per turn rather than kept for the session; the container mounts the persistent session workspace and session state, and is stopped and removed after the turn.
- `runtime-harness`: The input contract accepts prior session state and the run mode restores it before sending the new turn; the output contract exports updated state for the next turn while preserving per-turn site/text outputs.

## Impact

- **SQLite**: new `sessions` table and optional `session_id`/turn-order fields on runs; migrations are additive, and existing runs remain valid.
- **Backend**: session/turn service and routes, state store, per-session active-turn lock, orchestrator changes for workspace/state mounts, deletion/cascade, reconciliation, and tests.
- **Runtime harness**: input/output schema additions for state restore/export, session-aware workspace paths, and transcript size handling.
- **Frontend**: session list, conversation view, follow-up composer, per-turn status/output/site links, and session deletion; existing run pages remain.
- **Container execution**: a bind-mounted persistent session workspace plus an internal state mount; the container is still non-root, resource-limited, torn down after every turn, and reconciled on backend restart.
- **Documentation and verification**: setup/API docs, mock/smoke tests for a two-turn conversation, state-resume tests, and cleanup tests.
- **Dependency**: this builds on the implemented static-site run output. The completed `add-static-site-output` change should be archived/synced before this change is archived so the output contract is reflected in the main specs.
