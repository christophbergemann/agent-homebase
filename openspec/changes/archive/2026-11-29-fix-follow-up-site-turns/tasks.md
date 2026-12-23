## 1. Backend

- [x] 1.1 Find the previous successful turn's output for a session turn.
- [x] 1.2 Copy site files into the new turn's output before container start, excluding harness files.
- [x] 1.3 Add a recursive-copy unit test and a two-turn orchestrator test.
- [x] 1.4 Add `allow-downloads` to the site CSP.

## 2. Runtime and frontend

- [x] 2.1 Tell the agent the output directory already contains the current site on follow-ups.
- [x] 2.2 Add `allow-downloads` to the preview iframe.
- [x] 2.3 Update prompt and sandbox tests.

## 3. Recovery and verification

- [x] 3.1 Restore the affected session's turn output from its previous site and rebuild its artifacts.
- [x] 3.2 Confirm the repaired turn serves the full application.
- [x] 3.3 Confirm a download link works in the preview.
- [x] 3.4 Update docs and specs; rebuild backend, frontend, and runtime image.
