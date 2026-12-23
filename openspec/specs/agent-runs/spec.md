# Agent Runs Specification

## Purpose
Create, list, inspect, cancel, and delete agent runs, including lifecycle integrity, event history, concurrency, and restart reconciliation.
## Requirements
### Requirement: Run creation

The system SHALL create agent runs only as new turns of an existing session, using a non-empty prompt and an optional model override. Every run MUST be persisted with status `queued`, a server-generated identifier, a configuration snapshot (prompt and effective model), a creation timestamp, the owning session, a monotonically increasing turn index, and a durable queue entry. The system MUST NOT provide a standalone run creation path.

#### Scenario: Create a session turn with the configured model

- **WHEN** the user appends a non-empty prompt to an idle session without a model override
- **THEN** the system persists a queued turn using the configured provider model
- **AND** persists a queue entry for that run

#### Scenario: Create a run with a model override

- **WHEN** the user appends a non-empty prompt together with a model identifier
- **THEN** the persisted run records that identifier as its effective model

#### Scenario: Reject a standalone run

- **WHEN** a client submits a prompt without an existing session reference
- **THEN** the system rejects the request with an actionable validation error
- **AND** no run or queue entry is persisted

#### Scenario: Reject an empty prompt

- **WHEN** the user submits a prompt that is empty or whitespace-only
- **THEN** the system rejects the request with a validation error
- **AND** no run or queue entry is persisted

#### Scenario: Reject an unknown session

- **WHEN** the user creates a run for a session that does not exist
- **THEN** the system rejects the request with not-found
- **AND** no run or queue entry is persisted

#### Scenario: Reject creation without provider configuration

- **WHEN** the user submits a turn before provider settings have been saved
- **THEN** the system rejects the request with an actionable error
- **AND** no run or queue entry is persisted

### Requirement: Run listing and inspection

The system SHALL list runs in reverse creation order with optional status and session filtering and pagination. A run detail MUST include its status, timestamps, effective model, prompt, event history, artifact manifest, session identifier, and turn identifier. A queued run MUST include its current 1-based queue position, and run list entries MAY include queue positions for queued runs.

#### Scenario: List recent runs

- **WHEN** the user requests the run list
- **THEN** the system returns the most recently created runs first
- **AND** each entry includes identifier, status, effective model, creation time, session identifier, and turn identifier

#### Scenario: Filter by status

- **WHEN** the user requests the run list filtered to `failed`
- **THEN** only runs currently in `failed` status are returned

#### Scenario: Filter by session

- **WHEN** the user requests runs for a specific session
- **THEN** only that session's turns are returned in turn-index order

#### Scenario: Inspect a queued run

- **WHEN** the user requests a queued run by identifier
- **THEN** the response includes its queue position and enqueue time
- **AND** its session and turn identifiers

#### Scenario: Inspect a run

- **WHEN** the user requests an existing run by identifier
- **THEN** the system returns the run with its event history and artifact manifest
- **AND** requests for an unknown identifier return not-found

### Requirement: Run lifecycle integrity

The system SHALL model run status as exactly one of `queued`, `preparing`, `starting`, `running`, `cancelling`, `succeeded`, `failed`, or `cancelled`. Transitions MUST follow the defined order, terminal statuses (`succeeded`, `failed`, `cancelled`) MUST NOT change, and `started_at` and `finished_at` MUST be recorded at their respective boundaries.

#### Scenario: Advance through the lifecycle

- **WHEN** a queued run is scheduled and its container starts
- **THEN** its status advances through `preparing`, `starting`, and `running`
- **AND** `started_at` is set no later than the transition to `running`

#### Scenario: Terminal status is final

- **WHEN** a run has reached `succeeded`, `failed`, or `cancelled`
- **THEN** no further transition changes its status
- **AND** `finished_at` remains set

#### Scenario: Invalid transition is rejected

- **WHEN** an operation attempts to move a terminal run back to an active status
- **THEN** the system rejects the transition
- **AND** the persisted run is unchanged

### Requirement: Run event history

The system SHALL append an event for every status transition, every queue transition, and every recorded error, with a kind, message, and timestamp. Queue transition events MUST include enqueueing with position, pausing/resuming that affects the run, starting from the queue, and cancellation or deletion while queued. Events MUST be immutable and returned in chronological order.

#### Scenario: Status change is recorded

- **WHEN** a run transitions from `queued` to `preparing`
- **THEN** a `status` event describing the new status is appended

#### Scenario: Queue transition is recorded

- **WHEN** a run is enqueued, starts from the queue, or is cancelled while queued
- **THEN** an event describing the queue transition is appended

#### Scenario: Error is recorded

- **WHEN** a run fails because its container exited non-zero
- **THEN** an `error` event containing the exit code and an error summary is appended

### Requirement: Run cancellation

The system SHALL allow a queued or active run to be cancelled. Cancelling a queued run MUST remove its queue entry and finalize it as `cancelled` without starting a container. Cancelling an active run MUST set the run to `cancelling`, stop the container gracefully, escalate to a kill after the grace period, and finalize the run as `cancelled`. Cancelling a terminal run MUST be rejected without changing it.

#### Scenario: Cancel a queued run

- **WHEN** the user cancels a run in `queued` status
- **THEN** the run enters `cancelled`
- **AND** its queue entry is removed
- **AND** `finished_at` is recorded

#### Scenario: Cancel an active run

- **WHEN** the user cancels a run in `running` status
- **THEN** the run enters `cancelling`
- **AND** the backend stops the container and finalizes the run as `cancelled`
- **AND** `finished_at` is recorded

#### Scenario: Cancel a terminal run

- **WHEN** the user cancels a run that already succeeded or failed
- **THEN** the system rejects the request with a conflict
- **AND** the run is unchanged

### Requirement: Run deletion

The system SHALL allow deletion of terminal runs only. Deleting a turn MUST remove its database records, input, output, artifacts, log, and any queue entry, but MUST preserve the session workspace and state. Deletion of an active or queued run MUST be rejected.

#### Scenario: Delete a finished session turn

- **WHEN** the user deletes a terminal turn belonging to a session
- **THEN** the turn's records, input, output, artifacts, and log are removed
- **AND** the session workspace, state, and other turns remain intact

#### Scenario: Reject deleting an active or queued run

- **WHEN** the user attempts to delete a run that is queued or active
- **THEN** the system rejects the request with a conflict
- **AND** the run, its queue entry, and its files remain intact

### Requirement: Concurrency limit

The system SHALL enforce a configurable maximum number of simultaneously executing runs, defaulting to 2 and adjustable at runtime. Queued runs MUST remain `queued` and MUST NOT start a container until the scheduler grants a slot. The scheduler MUST grant at most one slot per queued run and MUST never start more than one turn of the same session.

#### Scenario: Queue beyond the limit

- **WHEN** the number of active runs equals the configured maximum and another run is enqueued
- **THEN** the new run remains `queued` with a queue position
- **AND** no container is created for it until an active run finishes

#### Scenario: Start a queued run after a slot frees

- **WHEN** an active run reaches a terminal status
- **THEN** the scheduler starts the next queued run in FIFO order
- **AND** the run receives a slot before container creation

#### Scenario: Respect the session limit

- **WHEN** a session already has an executing turn
- **THEN** the scheduler does not start another turn for that session

### Requirement: Restart reconciliation

On startup the system SHALL reconcile persisted active runs with containers labeled as managed by this application and reload the durable queue. A run with a live container MUST be adopted; a run whose container is absent MUST be finalized as `failed` with an interruption error and MUST NOT be requeued. Queued runs MUST remain eligible for scheduling in queue order, and stale or orphaned queue entries MUST be repaired as part of reconciliation.

#### Scenario: Adopt a live container

- **WHEN** the backend restarts while a run's container is still running
- **THEN** the run remains active and continues to be tracked to completion

#### Scenario: Finalize an orphaned run

- **WHEN** the backend restarts and an active run has no matching container
- **THEN** the run is finalized as `failed` with an error stating it was interrupted by a backend restart
- **AND** no new container is created for it
- **AND** it is not returned to the queue

#### Scenario: Resume queued runs

- **WHEN** the backend restarts with queued runs
- **THEN** the queue entries are reloaded in enqueue order
- **AND** runs start according to the persisted parallelism and paused state

### Requirement: Result-based completion for lingering containers

While a run container is active, the backend SHALL poll for `output/result.json`. When the harness result appears, the backend MUST allow a short grace period, stop the lingering container, capture the output, and finalize the run from the harness result: `succeeded` when the result says succeeded and the site entry exists, `failed` with the harness error when it says failed, and `cancelled` when it says cancelled. It MUST append a status event noting that the container was stopped after its result. The wall-clock timeout remains the fallback when no result appears.

#### Scenario: Harness finishes but the container lingers

- **WHEN** `output/result.json` reports success while the container is still running
- **THEN** the backend stops the container within a few seconds
- **AND** captures the artifacts and finalizes the run as `succeeded`
- **AND** records the harness finish rather than the wall-clock timeout

#### Scenario: Harness reports failure before exit

- **WHEN** `output/result.json` reports failure while the container is still running
- **THEN** the backend stops the container
- **AND** finalizes the run as `failed` with the harness error

#### Scenario: No result is written

- **WHEN** the container produces no `result.json` before the wall-clock limit
- **THEN** the backend stops the container and fails the run with the wall-clock error
- **AND** captures any partial artifacts for diagnosis

### Requirement: Queued run priority

The backend SHALL order queued runs by priority ascending and then by enqueue time. Interactive session turns MUST use the default priority, scheduled turns MUST use a lower priority, and the scheduler MUST NOT start a scheduled run while an interactive run is queued. At most one low-priority scheduled run may execute at once. Priority selection MUST NOT preempt an executing container.

#### Scenario: Priority order

- **WHEN** a scheduled run is enqueued before an interactive run
- **THEN** the queue orders the interactive run first

#### Scenario: Scheduled concurrency cap

- **WHEN** two scheduled runs could start and a slot is free
- **THEN** only one starts
- **AND** the other remains queued

