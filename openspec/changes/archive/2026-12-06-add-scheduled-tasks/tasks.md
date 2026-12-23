## 1. Backend data and API

- [x] 1.1 Add `scheduled_tasks`, `telegram_settings`, run priority/scheduled id, and session origin.
- [x] 1.2 Add schedule DTOs, repository CRUD/due queries, and validation.
- [x] 1.3 Add interval/daily next-run computation with server-local daily times.
- [x] 1.4 Add `/api/schedules` CRUD and Run now.
- [x] 1.5 Add Telegram settings endpoints with encrypted token storage and safe DTOs.

## 2. Execution

- [x] 2.1 Create/reuse a persistent scheduled session and append scheduled turns.
- [x] 2.2 Run a 30-second due-schedule loop and advance next-run times.
- [x] 2.3 Give scheduled runs lower priority and cap scheduled execution at one.
- [x] 2.4 Send "every run" Telegram notifications and record delivery events.
- [x] 2.5 Inject Telegram credentials and notification policy for important-update runs.
- [x] 2.6 Add the Telegram helper to the runtime image.

## 3. Console

- [x] 3.1 Add the Scheduled page with CRUD, cadence, tools, Run now, and session link.
- [x] 3.2 Add Telegram settings with token/chat id and test message.
- [x] 3.3 Add scheduled badges to runs and sessions.
- [x] 3.4 Update tests for schedules, Telegram settings, and priority.

## 4. Verification and docs

- [x] 4.1 Verify schedule creation, Run now, hidden session, and non-interactive queueing.
- [x] 4.2 Run backend/frontend/runtime tests and builds.
- [x] 4.3 Update README and `docs/setup.md`.
