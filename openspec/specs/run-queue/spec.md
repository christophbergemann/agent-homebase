# run-queue Specification

## Purpose
TBD - created by archiving change add-parallel-jobs-and-queueing. Update Purpose after archive.
## Requirements
### Requirement: Durable queue entries

The system SHALL persist exactly one queue entry for each run waiting to start, containing the run identifier, session identifier, and enqueue timestamp. A queue entry MUST be inserted in the same transaction as its session turn, MUST be removed when the run starts or is cancelled, and MUST survive backend restarts. Queue entries MUST NOT outlive their run.

#### Scenario: Enqueue a session turn

- **WHEN** a turn is appended to an idle session
- **THEN** the run is persisted with `queued` status
- **AND** a queue entry is persisted in the same transaction with the run and session identifiers

#### Scenario: Remove the entry when execution starts

- **WHEN** the scheduler starts a queued run
- **THEN** the execution task claims the run and removes its queue entry in one transaction
- **AND** the run leaves `queued` status

#### Scenario: Preserve the queue across restarts

- **WHEN** the backend restarts while runs are queued
- **THEN** the queued runs remain persisted with their queue entries and original enqueue order

### Requirement: FIFO ordering and positions

The system SHALL start queued runs in ascending enqueue time, breaking ties by queue entry identifier. It MUST expose 1-based queue positions in the same order. A newly enqueued run MUST receive the position after all currently waiting runs, and positions MUST be recomputed whenever the queue changes. The system MUST NOT reorder, prioritize, or preempt entries.

#### Scenario: Start queued runs in FIFO order

- **WHEN** several runs are queued and slots become available
- **THEN** the runs start in ascending enqueue time
- **AND** a run with an earlier enqueue time starts before a later one that could also start

#### Scenario: Expose queue positions

- **WHEN** the user requests the queue or a queued run
- **THEN** each waiting run reports its 1-based position in the current queue
- **AND** positions close up when a queued run starts or is cancelled

#### Scenario: One waiting turn per session

- **WHEN** a session already has a queued or executing turn
- **THEN** no second queue entry for that session can exist
- **AND** the queue never grants the same session two slots

### Requirement: Configurable parallelism

The system SHALL limit the number of simultaneously executing runs to a persisted `max_parallelism` setting. The default MUST be 2, the value MUST be at least 1, and it MUST NOT exceed a configurable safety ceiling that defaults to 16. The setting MUST be changeable at runtime without restarting the backend. Lowering the limit MUST NOT stop or preempt running jobs; the scheduler MUST wait for the executing count to fall below the new limit.

#### Scenario: Start up to the limit

- **WHEN** the queue contains more runs than available slots
- **THEN** the scheduler starts exactly enough runs to fill the available slots
- **AND** remaining runs stay queued with updated positions

#### Scenario: Change the limit at runtime

- **WHEN** the user raises `max_parallelism`
- **THEN** the scheduler starts additional queued runs immediately when slots become available
- **AND** no backend restart is required

#### Scenario: Lower the limit without preemption

- **WHEN** the user lowers `max_parallelism` below the number of executing runs
- **THEN** executing runs continue to completion
- **AND** no new run starts until the executing count is below the new limit

#### Scenario: Reject an invalid limit

- **WHEN** the user sets `max_parallelism` below 1 or above the configured ceiling
- **THEN** the system rejects the request with a validation error
- **AND** the persisted setting is unchanged

### Requirement: Queue pause and resume

The system SHALL allow an operator to pause and resume starting queued runs. Pausing MUST stop only new starts; executing runs MUST continue and release their slots normally. The paused state MUST be persisted and MUST remain in effect across backend restarts.

#### Scenario: Pause the queue

- **WHEN** the operator pauses the queue
- **THEN** no queued run starts while paused
- **AND** currently executing runs continue

#### Scenario: Resume the queue

- **WHEN** the operator resumes a paused queue
- **THEN** the scheduler starts queued runs up to the available slots

#### Scenario: Pause survives a restart

- **WHEN** the backend restarts while the queue is paused
- **THEN** the queue remains paused
- **AND** no queued run starts until the operator resumes it

### Requirement: Queue status API

The system SHALL expose the current queue state through `GET /api/queue`. The response MUST include whether the queue is paused, the configured maximum parallelism, the number of executing runs, the number of available slots, queued entries with their positions and run summaries, and the currently executing runs.

#### Scenario: Inspect an idle queue

- **WHEN** the user requests the queue while nothing is running or waiting
- **THEN** the response reports zero running and queued counts
- **AND** reports the full number of available slots

#### Scenario: Inspect an active queue

- **WHEN** the user requests the queue while runs are executing and waiting
- **THEN** the response lists executing runs and queued entries in FIFO order
- **AND** each queued entry includes its position, session identifier, enqueue time, and run summary

### Requirement: Queue control API

The system SHALL provide `PUT /api/queue/settings` to update `max_parallelism` and `POST /api/queue/pause` and `POST /api/queue/resume` to control starting. Every accepted change MUST be persisted before it takes effect and MUST wake the scheduler.

#### Scenario: Update settings

- **WHEN** the user submits a valid `maxParallelism`
- **THEN** the setting is persisted
- **AND** the scheduler re-evaluates available slots

#### Scenario: Pause and resume through the API

- **WHEN** the user calls the pause endpoint and later the resume endpoint
- **THEN** the persisted paused state changes accordingly
- **AND** the scheduler honors each change without a restart

### Requirement: Queued cancellation

The system SHALL allow a queued run to be cancelled through the existing run cancellation endpoint. Cancelling a queued run MUST remove its queue entry, transition it to `cancelled` with a finished timestamp, and append an event. Deleting a queued run or its session MUST remove the queue entry in the same transaction. Cancelling or deleting an executing run MUST NOT requeue it.

#### Scenario: Cancel a queued run

- **WHEN** the user cancels a run in `queued` status
- **THEN** the run becomes `cancelled`
- **AND** its queue entry is removed
- **AND** remaining queued runs move up in position

#### Scenario: Delete a session with a queued turn

- **WHEN** the user deletes a session whose only turn is queued and cancellation succeeds
- **THEN** the queue entry and turn are removed with the session

#### Scenario: Executing runs are not requeued

- **WHEN** an executing run is cancelled or fails after it was claimed
- **THEN** it reaches a terminal status
- **AND** no queue entry is recreated for it

### Requirement: Scheduler reconciliation

On startup the scheduler SHALL rebuild its view from persisted queue entries and executing runs. It MUST remove entries whose run is missing or terminal, backfill an entry for a queued run that lost one, preserve FIFO order, and release stale in-memory reservations. An executing run without a live container MUST be finalized as `failed` with an interruption error and MUST NOT be requeued.

#### Scenario: Rebuild the queue after restart

- **WHEN** the backend restarts with queued runs
- **THEN** the scheduler reloads their entries in enqueue order
- **AND** starts them according to the persisted parallelism and paused state

#### Scenario: Fail a claimed run with no container

- **WHEN** the backend restarts and an executing run has no matching managed container
- **THEN** the run is finalized as `failed` with an interruption error
- **AND** it is not returned to the queue

#### Scenario: Repair a missing or orphaned entry

- **WHEN** reconciliation finds a queued run without a queue entry or a queue entry without a queued run
- **THEN** it recreates or removes the entry so the queue matches persisted runs
- **AND** it preserves the enqueue order of valid entries

