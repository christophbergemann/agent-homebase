## Why

A follow-up turn starts with a fresh `output/` directory. In session `0646686d…`, the second turn fixed the site files inside the previous turn's directory, but the new turn's output had no `index.html`, so the harness replaced the working application with the text fallback. The session's site appeared broken even though the agent had done the work. The sandbox also blocks downloads, which was the original user complaint.

## What Changes

- Seed each follow-up turn's output directory with the previous successful site before the container starts, excluding harness files (`result.json`, `response.md`, `transcript.json`, `trace.json`).
- Tell the runtime in the system prompt that the output directory already contains the current site on follow-up turns, and to update it in place while keeping assets.
- Allow user-initiated downloads in the site sandbox (`allow-downloads` in both the iframe and the response CSP) so exporters and file links work.
- Repair the affected session by restoring its previous site files into the failed turn and rebuilding that turn's artifact manifest.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `run-output-capture`: Follow-up turns are seeded with the previous site.
- `run-site-preview`: The sandbox permits downloads.

## Impact

- **Backend**: `prepare_workspace` copies the previous successful output; site CSP adds `allow-downloads`.
- **Runtime**: prompt guidance and tests; image rebuild.
- **Frontend**: preview iframe adds `allow-downloads`.
- **Data**: existing sessions are unchanged except the repaired turn; future turns build incrementally.
