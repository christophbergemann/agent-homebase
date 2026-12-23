## Why

Users need recurring work — reports, tender checks, periodic document updates — without starting sessions by hand. Those runs must stay out of the way of interactive work, keep a stable workspace, and optionally report through Telegram.

## What Changes

- Add user-defined **scheduled tasks** with a prompt, tools, interval or daily cadence, enabled state, and Telegram mode.
- Give every schedule a persistent internal session so it can update the same document/site across runs; hide these sessions from the main Sessions list and keep them when a schedule is deleted.
- Add a **Scheduled** page with create/edit/delete, enable toggles, next/last run, Run now, and a link to the workspace session.
- Mark scheduled runs with priority so interactive runs go first and at most one scheduled run executes at a time.
- Add Telegram bot settings (encrypted token, chat id, test message) and per-schedule modes:
  - **every run** — the backend sends the final response or failure;
  - **important updates** — criteria are added to the run prompt and the agent decides via an in-image helper script.
- Add a scheduler loop that triggers due schedules every 30 seconds and advances next-run times.

## Capabilities

### New Capabilities

- `scheduled-tasks`: CRUD, cadence, scheduler loop, priority, persistent session, and Telegram delivery.

### Modified Capabilities

- `agent-runs`: Queued runs have priority; scheduled runs wait behind interactive work.
- `web-console`: Scheduled page and Telegram settings.

## Impact

- **Backend**: migration, schedule/Telegram services, `/api/schedules` and `/api/settings/telegram`, priority-aware queue selection, scheduled run notifications.
- **Runtime**: bundled Telegram helper at `/opt/homebase/telegram/send.mjs` and injected credentials for important-update runs.
- **Frontend**: Scheduled page, Telegram settings, run/session badges.
- **Data**: new tables/columns; existing data migrates with user origin and zero priority.
