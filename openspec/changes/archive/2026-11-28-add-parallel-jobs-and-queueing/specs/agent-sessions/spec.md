## MODIFIED Requirements

### Requirement: Session listing and inspection

The system SHALL list sessions with their title, turn count, last activity, and whether a turn is executing or waiting. Session detail MUST return metadata plus turns ordered by turn index, identify the latest turn, and identify any queued turn with its 1-based queue position. Unknown sessions MUST return not-found.

#### Scenario: List sessions

- **WHEN** the user requests the session list
- **THEN** sessions are returned with title, turn count, last activity, and active or waiting indicator
- **AND** the most recently active sessions appear first

#### Scenario: Inspect a session

- **WHEN** the user requests an existing session
- **THEN** the response includes the session metadata and its turns in turn-index order
- **AND** identifies the latest turn
- **AND** reports the queue position when the latest turn is waiting

#### Scenario: Unknown session

- **WHEN** the user requests a session that does not exist
- **THEN** the system returns not-found

### Requirement: Turn append and ordering

The system SHALL allow a non-empty prompt to be appended to a session as a new turn only when the session has no active or queued turn, with an optional model override. A turn MUST be persisted as a run with a monotonically increasing turn index, `queued` status, a reference to the session, and a durable queue entry. The system MUST reject an empty prompt, an unknown session, a turn created without provider configuration, or a turn appended while the session is busy.

#### Scenario: Append the first turn

- **WHEN** the user appends a prompt to a session with no turns
- **THEN** the turn is persisted with turn index 1, `queued` status, and a queue entry

#### Scenario: Append a follow-up turn

- **WHEN** the user appends a prompt to an idle session that already has terminal turns
- **THEN** the new turn receives the next turn index
- **AND** earlier turns remain unchanged

#### Scenario: Reject a turn while the session is busy

- **WHEN** the user appends a prompt while the session has an executing or queued turn
- **THEN** the system rejects the request with a conflict
- **AND** no turn or queue entry is persisted
- **AND** the existing turn continues

#### Scenario: Reject an invalid turn

- **WHEN** the prompt is empty, the session does not exist, or provider settings are missing
- **THEN** the system rejects the request with an actionable error
- **AND** no turn or queue entry is persisted

### Requirement: Persistent session workspace

Each session SHALL have a durable workspace that survives across turns and is mounted into every turn's container. Files created by earlier turns MUST be available to later turns. The workspace MUST be removed only when the session is deleted.

#### Scenario: Files persist between turns

- **WHEN** a turn creates a file in the session workspace and finishes
- **THEN** the next turn can read that file from the same workspace path

#### Scenario: Workspace survives container removal

- **WHEN** a turn's container is stopped and removed
- **THEN** the session workspace remains on the host

### Requirement: Turn execution serialization

A session MUST have at most one executing turn at a time and at most one queued turn awaiting execution. When a turn finishes, the session becomes idle and the composer MAY accept a new turn. Different sessions MAY execute concurrently up to the global parallelism limit.

#### Scenario: Start the session's queued turn

- **WHEN** a session has a queued turn and the scheduler grants it a slot
- **THEN** that turn executes
- **AND** the session accepts no new turn while it is queued or executing

#### Scenario: Run different sessions in parallel

- **WHEN** two sessions each have a queued turn and the global limit allows it
- **THEN** both turns may execute at the same time

#### Scenario: Reuse a session after completion

- **WHEN** a session's turn reaches a terminal status
- **THEN** the session becomes idle
- **AND** the user may append another turn
