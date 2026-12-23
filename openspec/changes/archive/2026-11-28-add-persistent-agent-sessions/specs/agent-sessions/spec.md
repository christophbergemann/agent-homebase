## ADDED Requirements

### Requirement: Session creation and title

The system SHALL allow a user to create a persistent session with an optional title. A session created without a title MUST receive a bounded auto-title derived from its first turn prompt. A new session MUST persist an identifier, title, workspace and state references, creation and update timestamps, and MUST start idle.

#### Scenario: Create a session with a title

- **WHEN** the user creates a session with a non-empty title
- **THEN** the system persists the session with that title
- **AND** the session starts idle with no turns

#### Scenario: Auto-title from the first turn

- **WHEN** the user creates a session without a title and appends its first turn
- **THEN** the session title is derived from that prompt and bounded to a reasonable length

#### Scenario: Session is listable after creation

- **WHEN** a session is created
- **THEN** it appears in the session list with zero turns and its creation time

### Requirement: Session listing and inspection

The system SHALL list sessions with their title, turn count, last activity, and whether a turn is executing. Session detail MUST return metadata plus turns ordered by turn index and identify the latest turn. Unknown sessions MUST return not-found.

#### Scenario: List sessions

- **WHEN** the user requests the session list
- **THEN** sessions are returned with title, turn count, last activity, and active indicator
- **AND** the most recently active sessions appear first

#### Scenario: Inspect a session

- **WHEN** the user requests an existing session
- **THEN** the response includes the session metadata and its turns in turn-index order
- **AND** identifies the latest turn

#### Scenario: Unknown session

- **WHEN** the user requests a session that does not exist
- **THEN** the system returns not-found

### Requirement: Turn append and ordering

The system SHALL allow a non-empty prompt to be appended to a session as a new turn, with an optional model override. A turn MUST be persisted as a run with a monotonically increasing turn index, `queued` status, and a reference to the session. The system MUST reject an empty prompt, an unknown session, or a turn created without provider configuration.

#### Scenario: Append the first turn

- **WHEN** the user appends a prompt to a session with no turns
- **THEN** the turn is persisted with turn index 1 and `queued` status

#### Scenario: Append a follow-up turn

- **WHEN** the user appends a prompt to a session that already has turns
- **THEN** the new turn receives the next turn index
- **AND** earlier turns remain unchanged

#### Scenario: Queue a turn while another is executing

- **WHEN** the user appends a prompt while the session already has an executing turn
- **THEN** the new turn is persisted as `queued`
- **AND** it does not start until the executing turn finishes

#### Scenario: Reject an invalid turn

- **WHEN** the prompt is empty, the session does not exist, or provider settings are missing
- **THEN** the system rejects the request with an actionable error
- **AND** no turn is persisted

### Requirement: Persistent session workspace

Each session SHALL have a durable workspace that survives across turns and is mounted into every turn's container. Files created by earlier turns MUST be available to later turns. The workspace MUST be removed only when the session is deleted.

#### Scenario: Files persist between turns

- **WHEN** a turn creates a file in the session workspace and finishes
- **THEN** the next turn can read that file from the same workspace path

#### Scenario: Workspace survives container removal

- **WHEN** a turn's container is stopped and removed
- **THEN** the session workspace remains on the host

#### Scenario: Standalone runs remain isolated

- **WHEN** a standalone run is created without a session
- **THEN** it uses its own run workspace and does not read or modify any session workspace

### Requirement: State persistence and integrity

The system SHALL persist the runtime transcript/state after a successful turn and restore it before the next turn. State promotion MUST be atomic, and a turn whose exported state cannot be validated or persisted MUST be finalized as `failed` while the previous session state remains intact.

#### Scenario: Persist state after a successful turn

- **WHEN** a turn completes successfully and exports valid state
- **THEN** the backend replaces the session state atomically
- **AND** the next turn starts from that state

#### Scenario: Reject invalid state

- **WHEN** the exported state is missing, malformed, unsupported, or exceeds the configured size limit
- **THEN** the turn is finalized as `failed`
- **AND** the previous session state remains unchanged

#### Scenario: First turn has no prior state

- **WHEN** the first turn of a session runs
- **THEN** it starts without restored state and exports state on success

### Requirement: Turn execution serialization

A session MUST have at most one executing turn at a time. Queued turns for the same session MUST execute in turn-index order. Different sessions MAY execute concurrently up to the global concurrency limit.

#### Scenario: Serialize turns in one session

- **WHEN** two turns are queued for the same session
- **THEN** only the lower turn index executes first
- **AND** the next turn starts only after the first reaches a terminal status

#### Scenario: Run different sessions in parallel

- **WHEN** two sessions each have a queued turn and the global limit allows it
- **THEN** both turns may execute at the same time

### Requirement: Session deletion

The system SHALL allow deletion of a session only when it has no active or queued turns. Deleting a session MUST remove its workspace, stored state, turns, events, artifacts, and session record. Deleting a session with an active or queued turn MUST be rejected.

#### Scenario: Delete an idle session

- **WHEN** the user deletes a session with no active or queued turns
- **THEN** the session, its turns, workspace, and state are removed
- **AND** subsequent requests for the session return not-found

#### Scenario: Reject deleting an active session

- **WHEN** the user attempts to delete a session with a queued or active turn
- **THEN** the system rejects the request with a conflict
- **AND** the session and its files remain intact
