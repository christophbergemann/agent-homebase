## 1. Runtime shutdown

- [x] 1.1 Bound `app.close()` to five seconds.
- [x] 1.2 Force a process exit one second after `runOnce` returns if handles remain.
- [x] 1.3 Keep result and state writes completed before shutdown.

## 2. Backend watchdog

- [x] 2.1 Poll for `output/result.json` while waiting for the container.
- [x] 2.2 Give a short grace period, then stop and kill the lingering container.
- [x] 2.3 Capture artifacts and reconcile status from the harness result.
- [x] 2.4 Record a status event when the container is stopped after the result.
- [x] 2.5 Add a lingering-container test alongside the timeout and cancel tests.

## 3. Recovery and verification

- [x] 3.1 Mark the affected run succeeded from its `succeeded` result, set its finish time, and promote `state-out.json`.
- [x] 3.2 Run backend and runtime tests; rebuild the runtime image and backend.
- [x] 3.3 Update docs and specs.
