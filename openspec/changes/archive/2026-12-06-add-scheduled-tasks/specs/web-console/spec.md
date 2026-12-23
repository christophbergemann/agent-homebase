## ADDED Requirements

### Requirement: Scheduled task console

The console SHALL provide a Scheduled page listing schedules with name, cadence, tools, Telegram mode, enabled switch, next and last run, last status, and actions to edit, delete, run now, and open the workspace session. It MUST provide a create/edit dialog for prompt, tools, interval or daily cadence, enabled state, and Telegram mode with criteria. The Settings page MUST provide Telegram bot token and chat id fields plus a test action.

#### Scenario: Manage a schedule

- **WHEN** the user creates or edits a scheduled task
- **THEN** the dialog collects name, prompt, tools, cadence, enabled state, and Telegram mode
- **AND** the list reflects the saved schedule, next run, and status

#### Scenario: Toggle and run

- **WHEN** the user toggles a schedule or chooses Run now
- **THEN** the schedule updates or a low-priority run is queued
- **AND** the card shows the latest status

#### Scenario: Telegram settings

- **WHEN** the user saves Telegram credentials
- **THEN** the token is never echoed back
- **AND** a test button reports delivery success or failure

#### Scenario: Scheduled badges

- **WHEN** a scheduled run or session is shown
- **THEN** run history marks it as scheduled
- **AND** the internal session shows a scheduled badge when opened from the schedule
