## MODIFIED Requirements

### Requirement: Run creation

The system SHALL allow the user to create an agent run from a non-empty prompt, with an optional model override and an optional session reference. A standalone run is persisted without a session. A run created with a session reference is persisted as the session's next turn with a monotonically increasing turn index. Every run MUST be persisted with status `queued`, a server-generated identifier, a configuration snapshot (prompt and effective model), and a creation timestamp.

#### Scenario: Create a standalone run with the configured model

- **WHEN** the user submits a non-empty prompt without a model override or session
- **THEN** the system persists a standalone run in `queued` status using the configured provider model

#### Scenario: Create a run with a model override

- **WHEN** the user submits a non-empty prompt together with a model identifier
- **THEN** the persisted run records that identifier as its effective model

#### Scenario: Create a session turn

- **WHEN** the user creates a run with an existing session reference
- **THEN** the run is persisted with that session and the next turn index

#### Scenario: Reject an empty prompt

- **WHEN** the user submits a prompt that is empty or whitespace-only
- **THEN** the system rejects the request with a validation error
- **AND** no run is persisted

#### Scenario: Reject an unknown session

- **WHEN** the user creates a run for a session that does not exist
- **THEN** the system rejects the request with not-found
- **AND** no run is persisted

#### Scenario: Reject creation without provider configuration

- **WHEN** the user submits a run before provider settings have been saved
- **THEN** the system rejects the request with an actionable error
- **AND** no run is persisted

### Requirement: Run listing and inspection

The system SHALL list runs in reverse creation order with optional status and session filtering and pagination. A run detail MUST include its status, timestamps, effective model, prompt, event history, artifact manifest, and optional session and turn identifiers.

#### Scenario: List recent runs

- **WHEN** the user requests the run list
- **THEN** the system returns the most recently created runs first
- **AND** each entry includes identifier, status, effective model, creation time, and session identifiers when present

#### Scenario: Filter by status

- **WHEN** the user requests the run list filtered to `failed`
- **THEN** only runs currently in `failed` status are returned

#### Scenario: Filter by session

- **WHEN** the user requests runs for a specific session
- **THEN** only that session's turns are returned in turn-index order

#### Scenario: Inspect a run

- **WHEN** the user requests an existing run by identifier
- **THEN** the system returns the run with its event history and artifact manifest
- **AND** requests for an unknown identifier return not-found

### Requirement: Run deletion

The system SHALL allow deletion of terminal runs only. Deleting a standalone run MUST remove its database records and its run directory, including workspace and captured output. Deleting a session turn MUST remove that turn's records, input, output, artifacts, and log, but MUST preserve the session workspace and state. Deletion of an active run MUST be rejected.

#### Scenario: Delete a finished standalone run

- **WHEN** the user deletes a terminal standalone run
- **THEN** the run, its events, its artifacts, and its run directory are removed
- **AND** subsequent requests for that run return not-found

#### Scenario: Delete a finished session turn

- **WHEN** the user deletes a terminal turn belonging to a session
- **THEN** the turn's records, input, output, artifacts, and log are removed
- **AND** the session workspace, state, and other turns remain intact

#### Scenario: Reject deleting an active run

- **WHEN** the user attempts to delete a run that is still active
- **THEN** the system rejects the request with a conflict
- **AND** the run and its files remain intact

### Requirement: Restart reconciliation

On startup the system SHALL reconcile persisted active runs with containers labeled as managed by this application. A run with a live container MUST be adopted; a run whose container is absent MUST be finalized as `failed` with an interruption error. Queued runs MUST remain eligible for scheduling, and queued session turns MUST resume in turn-index order.

#### Scenario: Adopt a live container

- **WHEN** the backend restarts while a run's container is still running
- **THEN** the run remains active and continues to be tracked to completion

#### Scenario: Finalize an orphaned run

- **WHEN** the backend restarts and an active run has no matching container
- **THEN** the run is finalized as `failed` with an error stating it was interrupted by a backend restart
- **AND** no new container is created for it

#### Scenario: Resume queued session turns

- **WHEN** the backend restarts with queued turns in one or more sessions
- **THEN** the queued turns are re-enqueued
- **AND** turns within each session execute in turn-index order
