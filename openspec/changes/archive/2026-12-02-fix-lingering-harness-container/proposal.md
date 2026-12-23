## Why

A session turn finished its work, wrote `result.json` with status `succeeded`, and produced all site artifacts — but the container process stayed alive. The backend waited until the 4-hour wall-clock limit and marked the run failed. The user saw a timeout even though the deliverable was complete. The runtime's `app.close()` can leave background handles open, and the backend had no completion signal other than container exit.

## What Changes

- Make the runtime exit after a completed run even if Nest/runtime handles remain: bound `app.close()` and force a process exit shortly after `runOnce` returns.
- Add a backend completion watchdog: while a container runs, poll for `output/result.json`; when it appears, give the harness a short grace period, stop the lingering container, and finalize from the harness result.
- Reconcile the run status from `result.json` in that path, including success when the site exists and failure when the harness reported failure.
- Recover the affected run: mark it succeeded, record the harness finish time, and promote its state-out file.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `runtime-harness`: Bounded shutdown and forced exit after result metadata.
- `agent-runs`: Completion from the harness result when the container lingers.

## Impact

- **Runtime**: `main.ts` forced exit and `execute.ts` bounded `app.close()`.
- **Backend**: result polling in the monitor loop, container stop, and status reconciliation.
- **Data**: the affected run is repaired from its existing result and state artifacts.
- **No API or UI changes.**
