## Why

A session can only convey intent through prompt text. Users need to hand the agent source material — PDFs, spreadsheets, images, audio, archives — and have it persist for follow-up turns. Today the agent can only see files it creates itself.

## What Changes

- Add session attachment APIs: upload raw bytes, list, download, and delete files stored under the session workspace at `files/`.
- Mount that directory at `/workspace/files` for every turn and tell the agent in the system prompt to read attachments first and treat them as read-only.
- Sanitize file names, reject path traversal and platform-reserved names, deduplicate collisions with numbered suffixes, and write uploads atomically.
- Enforce per-file, per-session total, and file-count limits, configurable through `HOMEBASE_SESSION_FILE_LIMIT_BYTES`, `HOMEBASE_SESSION_FILES_TOTAL_LIMIT_BYTES`, and `HOMEBASE_SESSION_FILES_MAX_COUNT`.
- Add a **Session files** panel to the session view with a file picker, drag and drop, download, and remove; allow attaching files in the New Session dialog so the first turn receives them.

## Capabilities

### New Capabilities

- `session-files`: Attachment storage, safety limits, agent access, and console controls.

### Modified Capabilities

- None.

## Impact

- **Backend**: new `/api/sessions/{id}/files` routes, `SessionService` file methods, DTOs, config limits, and tests.
- **Runtime**: system prompt names `/workspace/files`; no image change (files travel through the bind-mounted workspace).
- **Frontend**: attachment panel, drag and drop, upload-before-first-turn flow, API/hooks, and tests.
- **Storage**: uploads live under `data/sessions/<id>/workspace/files/`, persist across turns, and are deleted with the session.
