# Web Console Specification

## Purpose
Define the shared theming and interaction layer for the single-page console: Radix-based components for tabs, dialogs, checkboxes, switches, and toggle groups, plus the dark black-and-green palette used across every page.

## Requirements

### Requirement: Shared interaction components

The frontend SHALL build interactive chrome from shared Radix-based components rather than raw control elements, covering tabs, modal dialogs, checkboxes, switches, and single-select toggle groups.

#### Scenario: Turn output tabs

- **WHEN** a session turn has a captured site and a text response
- **THEN** the turn view offers `Built output` and `Agent response` tabs
- **AND** the built output is selected first
- **AND** arrow keys and Home/End move between the tabs

#### Scenario: New session dialog

- **WHEN** the user activates `New session`
- **THEN** a modal dialog collects an optional task, the first message, and the skill selection
- **AND** choosing a task pre-selects its skills and shows an instruction preview
- **AND** the title is not requested; it is derived from the first message
- **AND** starting creates the session, queues the first turn, and opens the session
- **AND** `Escape` or `Close` dismisses it and clears the draft
- **AND** a failed first turn keeps the dialog open, shows the error, and links to the created session

#### Scenario: Stored skill key toggle

- **WHEN** a skill has a stored credential
- **THEN** `Use stored key` is a switch whose state reflects `useKey`
- **AND** toggling it updates the stored preference without deleting the credential

#### Scenario: Run status filters

- **WHEN** the run list is shown
- **THEN** the status filters form a single-select toggle group
- **AND** selecting `All` clears the status filter

#### Scenario: Expanded site preview

- **WHEN** the user activates `Expand` on a run site
- **THEN** a full-screen modal preview opens with the sandboxed iframe
- **AND** the preview is limited to the dialog's content area
- **AND** closing it restores the inline preview

### Requirement: Task management page

The console SHALL provide a Tasks page that lists task templates with their name, description, pre-selected skills, and an expandable instructions preview. It MUST support creating and editing tasks in a dialog, deleting with confirmation, and offering the report and tender-analysis starters when the list is empty. The New Session dialog SHALL offer the same tasks in a picker and keep the chosen task's skill selection adjustable.

#### Scenario: Manage tasks

- **WHEN** the user creates or edits a task
- **THEN** the dialog collects name, optional description, instructions, and skills
- **AND** the list reflects the saved task

#### Scenario: Pick a task for a session

- **WHEN** the user selects a task in the New Session dialog
- **THEN** the task's skills are checked and remain adjustable
- **AND** the task description and instructions preview are visible

#### Scenario: Session shows its task

- **WHEN** a session was created from a task
- **THEN** the session list and detail show a task badge with the snapshot name
- **AND** the turn history shows the user's message rather than the composed task prompt

### Requirement: Console theme

The frontend SHALL use a dark black-and-green palette across every page, with a restrained terminal influence.

#### Scenario: Consistent surfaces and accents

- **WHEN** any page renders
- **THEN** surfaces use near-black greens, borders use muted green, and primary actions, focus rings, and active states use green
- **AND** no page retains the previous blue, purple, or sky accents

#### Scenario: Subtle backdrop

- **WHEN** the app shell loads
- **THEN** the page background shows a faint green grid and glow
- **AND** text selection and scrollbars use the same green family

#### Scenario: Readable muted text and fields

- **WHEN** a page shows labels, helper text, metadata, or an editable field
- **THEN** muted text stays clearly readable against its surface
- **AND** text inputs, textareas, and selects use a surface lighter than the surrounding card with a visible border
- **AND** placeholders remain legible while staying dimmer than entered values

#### Scenario: Readable status colors

- **WHEN** a run status is rendered
- **THEN** queued and cancelled states use muted neutrals, active states use green, cancelling uses amber, failed uses rose, and succeeded uses emerald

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

### Requirement: Provider model selectors

The console SHALL populate the default-model field in Settings and the per-turn model override from the provider model list. The Settings field MUST offer a refresh action and fall back to manual entry when discovery fails or provider settings are not yet saved. The session override MUST include a `Provider default` option and keep a currently selected id visible even if the provider no longer lists it.

#### Scenario: Default model dropdown

- **WHEN** provider settings are configured and models are available
- **THEN** the Settings default-model field is a dropdown of those ids
- **AND** the current model is selected
- **AND** Refresh models reloads the list

#### Scenario: Manual fallback

- **WHEN** model discovery fails or provider settings are not configured
- **THEN** the field accepts a manually entered model id

#### Scenario: Session model override

- **WHEN** the user opens the session composer with models available
- **THEN** the override dropdown lists `Provider default` first
- **AND** the user can choose any available model for that turn
