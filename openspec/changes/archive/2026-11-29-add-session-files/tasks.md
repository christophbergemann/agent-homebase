## 1. Backend storage and API

- [x] 1.1 Add session file DTOs and configurable per-file, total, and count limits.
- [x] 1.2 Store attachments under the session workspace `files/` directory with atomic writes.
- [x] 1.3 Add upload, list, download, and delete routes under `/api/sessions/{id}/files`.
- [x] 1.4 Sanitize names, reject traversal and reserved names, and deduplicate collisions.
- [x] 1.5 Skip symlinks and non-files when listing, reading, and deleting.
- [x] 1.6 Add unit and route tests, including a body larger than the global limit.

## 2. Agent access

- [x] 2.1 Mention `/workspace/files` in the runtime system prompt and mark attachments read-only.
- [x] 2.2 Update runtime prompt tests.

## 3. Console

- [x] 3.1 Add the session files panel with add, drag and drop, download, and remove.
- [x] 3.2 Allow attaching files in the New Session dialog and upload them before the first turn.
- [x] 3.3 Show upload errors, sizes, and upload times.
- [x] 3.4 Add frontend tests for listing, removing, and upload-before-turn.

## 4. Verification and docs

- [x] 4.1 Upload a file through the browser and confirm it lands in the session workspace.
- [x] 4.2 Confirm download returns the original bytes and remove deletes the file.
- [x] 4.3 Document limits and configuration in README, `docs/setup.md`, and `.env.example`.
- [x] 4.4 Run backend/runtime/frontend tests and rebuild the backend.
