# Agent Runs Specification

## Purpose
Create, list, inspect, cancel, and delete agent runs, including lifecycle integrity, event history, concurrency, and restart reconciliation.

## Requirements
### Requirement: Run creation

The system SHALL allow a user to create an agent run from a non-empty prompt, with an optional model override. It MUST persist the run with status `queued`, a server-generated identifier, a configuration snapshot (prompt and effective model), and a creation timestamp, and return the persisted run.

#### Scenario: Create a run with the configured model

- **WHEN** the user submits a non-empty prompt without a model override
- **THEN** the system persists a run in `queued` status using the configured provider model
- **AND** the response includes the run identifier, status, prompt, effective model, and creation time

#### Scenario: Create a run with a model override

- **WHEN** the user submits a non-empty prompt together with a model identifier
- **THEN** the persisted run records that identifier as its effective model

#### Scenario: Reject an empty prompt

- **WHEN** the user submits a prompt that is empty or whitespace-only
- **THEN** the system rejects the request with a validation error
- **AND** no run is persisted

#### Scenario: Reject creation without provider configuration

- **WHEN** the user submits a run before provider settings have been saved
- **THEN** the system rejects the request with an actionable error
- **AND** no run is persisted

### Requirement: Run listing and inspection

The system SHALL list runs in reverse creation order with optional status filtering and pagination. A run detail MUST include its status, timestamps, effective model, prompt, event history, and artifact manifest.

#### Scenario: List recent runs

- **WHEN** the user requests the run list
- **THEN** the system returns the most recently created runs first
- **AND** each entry includes identifier, status, effective model, and creation time

#### Scenario: Filter by status

- **WHEN** the user requests the run list filtered to `failed`
- **THEN** only runs currently in `failed` status are returned

#### Scenario: Inspect a run

- **WHEN** the user requests an existing run by identifier
- **THEN** the system returns the run with its event history ordered by time and its current artifact manifest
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

The system SHALL append an event for every status transition and every recorded error, with a kind, message, and timestamp. Events MUST be immutable and returned in chronological order.

#### Scenario: Status change is recorded

- **WHEN** a run transitions from `queued` to `preparing`
- **THEN** a `status` event describing the new status is appended

#### Scenario: Error is recorded

- **WHEN** a run fails because its container exited non-zero
- **THEN** an `error` event containing the exit code and an error summary is appended

### Requirement: Run cancellation

The system SHALL allow an active run to be cancelled. Cancellation MUST set the run to `cancelling`, stop the container gracefully, escalate to a kill after the grace period, and finalize the run as `cancelled`. Cancelling a terminal run MUST be rejected without changing it.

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

The system SHALL allow deletion of terminal runs only. Deleting a run MUST remove its database records and its run directory, including workspace and captured output. Deletion of an active run MUST be rejected.

#### Scenario: Delete a finished run

- **WHEN** the user deletes a run in `succeeded`, `failed`, or `cancelled` status
- **THEN** the run, its events, its artifacts, and its run directory are removed
- **AND** subsequent requests for that run return not-found

#### Scenario: Reject deleting an active run

- **WHEN** the user attempts to delete a run that is still active
- **THEN** the system rejects the request with a conflict
- **AND** the run and its files remain intact

### Requirement: Concurrency limit

The system SHALL enforce a configurable maximum number of simultaneously executing runs. Runs beyond that limit MUST remain `queued` and MUST NOT start a container until a slot is available.

#### Scenario: Queue beyond the limit

- **WHEN** the number of active runs equals the configured maximum and another run is created
- **THEN** the new run remains `queued`
- **AND** no container is created for it until an active run finishes

#### Scenario: Start a queued run after a slot frees

- **WHEN** an active run reaches a terminal status
- **THEN** a queued run is scheduled automatically

### Requirement: Restart reconciliation

On startup the system SHALL reconcile persisted active runs with containers labeled as managed by this application. A run with a live container MUST be adopted; a run whose container is absent MUST be finalized as `failed` with an interruption error. Queued runs MUST remain eligible for scheduling.

#### Scenario: Adopt a live container

- **WHEN** the backend restarts while a run's container is still running
- **THEN** the run remains active and continues to be tracked to completion

#### Scenario: Finalize an orphaned run

- **WHEN** the backend restarts and an active run has no matching container
- **THEN** the run is finalized as `failed` with an error stating it was interrupted by a backend restart
- **AND** no new container is created for it
