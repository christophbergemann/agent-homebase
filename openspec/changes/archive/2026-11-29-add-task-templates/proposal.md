## Why

Recurring jobs such as report generation and public tender analysis are retyped as long prompts for every session. Users need reusable task briefs that combine a fixed instruction block with the specific message for that session, and that carry the right tools with them.

## What Changes

- Add user-definable task templates with a name, optional description, instructions, and pre-selected skills, managed from a new **Tasks** page.
- Offer editable starter templates for report generation and public tender analysis when the task list is empty.
- Let the New Session dialog pick a task; choosing one pre-selects its skills (still adjustable) and previews the instructions.
- Compose the first turn as `task instructions + blank line + session message`; later turns send only the message.
- Snapshot the task name and instructions on the session so edits or deletion never alter existing sessions.
- Store both the composed prompt and the user's original message on the run; show the message in history and use it for LLM title generation.
- Show a task badge on sessions and expose task metadata in session responses.

## Capabilities

### New Capabilities

- `task-templates`: CRUD, validation, starter examples, and session integration for reusable task briefs.

### Modified Capabilities

- `agent-sessions`: Sessions can start from a task; the first turn is composed and the task is snapshotted.
- `web-console`: The Tasks page and the New Session task picker.

## Impact

- **Backend**: `tasks` table, task CRUD API, `TaskService`, session columns for task snapshot, `runs.user_prompt`, and first-turn composition in `append_turn`.
- **Frontend**: Tasks page, shared `SkillPicker`, task picker in the New Session dialog, task badges, and message-first display in run history.
- **Data**: Existing sessions and runs migrate with empty task fields and a null user prompt.
- **No new configuration or runtime image changes.**
