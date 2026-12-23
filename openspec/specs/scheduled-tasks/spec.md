# Scheduled Tasks Specification

## Purpose
Define user-scheduled recurring runs with persistent workspaces, low-priority queueing, and optional Telegram delivery.

## Requirements

### Requirement: Scheduled task management

The system SHALL let the user create, list, update, delete, enable, disable, and run scheduled tasks. Each schedule MUST have a non-empty name and prompt, validated skills, a cadence of either an interval (5 to 10,080 minutes) or a daily `HH:MM` time, an enabled flag, and a Telegram mode of `off`, `always`, or `important` (which requires criteria text). The system MUST compute and store the next run time. Deleting a schedule MUST keep its workspace session by returning it to the normal session list.

#### Scenario: Create an interval schedule

- **WHEN** the user creates an enabled schedule with an interval of 60 minutes
- **THEN** it is stored with a next run time one hour later
- **AND** it appears in the schedule list

#### Scenario: Create a daily schedule

- **WHEN** the user creates a daily schedule at `09:30`
- **THEN** the next run is the next `09:30` in the server's local timezone

#### Scenario: Validate the schedule

- **WHEN** the name or prompt is empty, an interval is out of range, the time is malformed, a skill is unknown, or important mode has no criteria
- **THEN** the request is rejected with a validation error

#### Scenario: Delete keeps the workspace

- **WHEN** a schedule with a session is deleted
- **THEN** the schedule is removed
- **AND** its session becomes a normal user session and remains accessible

### Requirement: Scheduler execution

The backend SHALL check for due enabled schedules every 30 seconds. A due schedule MUST reuse or create one persistent session owned by that schedule, append a low-priority turn, and advance the next run time. If the previous turn is still active, the occurrence MUST be skipped and the next run advanced. Trigger errors MUST be recorded on the schedule and MUST NOT stop the scheduler. **Run now** MUST queue the same low-priority turn without changing the next run time.

#### Scenario: Trigger a due schedule

- **WHEN** an enabled schedule reaches its next run time
- **THEN** a turn is queued in its persistent session
- **AND** the schedule's last run and next run are updated

#### Scenario: Skip an overlapping occurrence

- **WHEN** the schedule's previous turn is still queued or running
- **THEN** no new turn is created for that occurrence
- **AND** the next run time advances

#### Scenario: Run now

- **WHEN** the user activates Run now
- **THEN** a low-priority turn is queued immediately
- **AND** the scheduled next run time is unchanged

### Requirement: Low-priority scheduling

Scheduled runs MUST use a lower priority than interactive runs. Interactive queued runs MUST start before scheduled runs. At most one scheduled run may execute at a time. A scheduled run MUST wait while any interactive run is queued. Priority MUST NOT preempt a running container.

#### Scenario: Interactive work goes first

- **WHEN** one interactive and one scheduled run are queued with one free slot
- **THEN** the interactive run starts first
- **AND** the scheduled run remains queued

#### Scenario: One scheduled run at a time

- **WHEN** multiple scheduled runs are queued
- **THEN** only one scheduled run executes concurrently

### Requirement: Telegram settings

The system SHALL store a Telegram bot token encrypted with the application secret store and a chat id separately. The API MUST return only whether the token is present and a masked hint. A blank token update MUST preserve the stored token. A test endpoint MUST send a test message and report success or a redacted error.

#### Scenario: Save and preserve Telegram credentials

- **WHEN** the user saves a bot token and chat id, then later changes only the chat id
- **THEN** the token remains stored
- **AND** no plaintext token is returned or logged

#### Scenario: Test delivery

- **WHEN** the user sends a test message
- **THEN** the system reports whether Telegram accepted it
- **AND** errors do not include the bot token

### Requirement: Telegram delivery modes

A schedule's **every run** mode MUST cause the backend to send the final response text or the failure/cancellation error after each run and record a `telegram` run event. Delivery failure MUST NOT change the run status. The **important updates** mode MUST add the user's criteria and the helper path to the run prompt and inject Telegram credentials only for that run; the agent decides whether to send a message. If Telegram is not configured, important-mode prompts MUST tell the agent to skip notifications.

#### Scenario: Every-run notification

- **WHEN** a scheduled run finishes with Telegram set to every run
- **THEN** the backend sends the response or failure text
- **AND** records whether delivery succeeded

#### Scenario: Important-update notification

- **WHEN** a scheduled run uses important mode and Telegram is configured
- **THEN** the prompt includes the criteria and helper instructions
- **AND** the container receives the Telegram token and chat id only for that run
- **AND** the agent sends a message only when it judges the update important

#### Scenario: Missing Telegram configuration

- **WHEN** important mode is used without Telegram settings
- **THEN** the prompt instructs the agent to skip notifications
- **AND** the run still completes normally

### Requirement: Scheduled visibility

Scheduled sessions MUST NOT appear in the main session list. Sessions and runs created by schedules MUST identify their origin, and the console MUST offer an **Open session** action from the schedule. Runs created by schedules MUST show a scheduled indicator in run history.

#### Scenario: Hide scheduled sessions from the session list

- **WHEN** a schedule creates its workspace session
- **THEN** the session is absent from the main Sessions list
- **AND** it is reachable from the schedule card

#### Scenario: Mark scheduled runs

- **WHEN** run history includes a scheduled run
- **THEN** it shows a scheduled indicator

