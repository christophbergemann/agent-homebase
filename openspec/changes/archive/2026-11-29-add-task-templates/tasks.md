## 1. Data and API

- [x] 1.1 Add the `tasks` table, session task snapshot columns, and `runs.user_prompt`.
- [x] 1.2 Add task DTOs, repository CRUD, and service validation.
- [x] 1.3 Add `GET/POST /api/tasks` and `PUT/DELETE /api/tasks/{id}`.
- [x] 1.4 Validate names, instructions, descriptions, and skill names.
- [x] 1.5 Return task id/name in session responses.

## 2. Session integration

- [x] 2.1 Accept `taskId` when creating a session, snapshot the name and instructions, and default skills from the task.
- [x] 2.2 Compose the task instructions with the first message only.
- [x] 2.3 Store the original message on the run and use it for title generation.
- [x] 2.4 Add backend tests for CRUD, validation, snapshots, and composition.

## 3. Console

- [x] 3.1 Add the Tasks page with list, create, edit, delete, and instructions preview.
- [x] 3.2 Offer report and tender-analysis starters that prefill the form.
- [x] 3.3 Add a shared SkillPicker and use it in tasks and the New Session dialog.
- [x] 3.4 Add the task picker with skill pre-selection and instruction preview.
- [x] 3.5 Show task badges and the user message in session/run history.
- [x] 3.6 Add frontend tests for tasks and task-driven sessions.

## 4. Verification and docs

- [x] 4.1 Verify task creation, starter prefills, picker pre-selection, composition, and the task badge in the browser.
- [x] 4.2 Confirm editing a task does not change an existing session.
- [x] 4.3 Update README and `docs/setup.md`.
- [x] 4.4 Run backend/frontend tests and rebuild both.
