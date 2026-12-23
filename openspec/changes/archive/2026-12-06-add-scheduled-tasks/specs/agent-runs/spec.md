## ADDED Requirements

### Requirement: Queued run priority

The backend SHALL order queued runs by priority ascending and then by enqueue time. Interactive session turns MUST use the default priority, scheduled turns MUST use a lower priority, and the scheduler MUST NOT start a scheduled run while an interactive run is queued. At most one low-priority scheduled run may execute at once. Priority selection MUST NOT preempt an executing container.

#### Scenario: Priority order

- **WHEN** a scheduled run is enqueued before an interactive run
- **THEN** the queue orders the interactive run first

#### Scenario: Scheduled concurrency cap

- **WHEN** two scheduled runs could start and a slot is free
- **THEN** only one starts
- **AND** the other remains queued
