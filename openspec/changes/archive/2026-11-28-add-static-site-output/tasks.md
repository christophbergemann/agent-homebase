## 1. Runtime harness: site-first output

- [x] 1.1 Update `runtime/src/run/prompt.ts` to require a static site at `/workspace/output/index.html`, relative asset paths, HTML/CSS/JS, equations, images, graphics, and the no-secrets/no-parent-access rules.
- [x] 1.2 Add a minimal HTML fallback writer that escapes the final assistant message and writes `output/index.html` atomically.
- [x] 1.3 Update `runtime/src/run/execute.ts` so an agent-written `index.html` is always preserved and the fallback is written only when it is missing.
- [x] 1.4 Keep `response.md` as an optional secondary artifact; stop treating it as the required primary output.
- [x] 1.5 Update result/failure handling so a successful exit requires a site entry, and no site plus no final text is a failed run.
- [x] 1.6 Add harness tests for fallback-site generation, escaping, agent-site preservation, optional `response.md`, and missing-output failure.
- [x] 1.7 Run the harness on the host against the mock provider and verify `index.html`, `result.json`, and the fallback text.

## 2. Backend capture and finalization

- [x] 2.1 Extend `CaptureOutcome` with explicit site-entry availability and keep response-text availability for fallback.
- [x] 2.2 Capture `index.html` first, before the recursive asset walk, and exclude it from the later walk.
- [x] 2.3 Enforce the per-file/total limits for the entry: missing, unreadable, or oversized `index.html` fails the run; secondary assets keep skip-on-limit behavior.
- [x] 2.4 Update the manifest/artifact tests to cover site entries and assets.
- [x] 2.5 Update `reconcile_harness_status` to require a captured site entry instead of `response.md`, with distinct missing and oversized errors.
- [x] 2.6 Update orchestrator fake-Docker fixtures and tests to write `index.html` and assert success.
- [x] 2.7 Add tests for entry-first capture, oversized-entry failure, and secondary-asset skipping.
- [x] 2.8 Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.

## 3. Backend site serving

- [x] 3.1 Add `GET /api/runs/{id}/site` and `GET /api/runs/{id}/site/{*path}` routes.
- [x] 3.2 Implement manifest-only resolution for exact files, root entry, directory `index.html`, and extensionless SPA fallback.
- [x] 3.3 Reject absolute paths, `..`, backslashes, NUL bytes, unlisted files, skipped files, and canonical paths outside the output root.
- [x] 3.4 Return conflict for active runs and not-found for missing/skipped entries.
- [x] 3.5 Add content-type handling for HTML, JS/MJS, CSS, JSON, SVG, WASM, images, fonts, and unknown files.
- [x] 3.6 Add inline-serving headers: sandbox CSP, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cache-Control: no-store`, and no `Content-Disposition`.
- [x] 3.7 Add backend tests for root, assets, directory index, SPA fallback, missing extensions, traversal, unlisted files, active runs, skipped entries, and headers.
- [x] 3.8 Manually verify status codes, MIME types, and headers with `curl` against a real run.

## 4. Frontend site preview

- [x] 4.1 Add `api.siteUrl(runId)` and a site-availability helper based on the artifact manifest.
- [x] 4.2 Add a `SitePreview` component using a sandboxed iframe with `sandbox="allow-scripts"` and `referrerPolicy="no-referrer"`.
- [x] 4.3 Replace the Markdown-primary run-detail panel with the site preview, an active-run placeholder, Markdown fallback, and no-output state.
- [x] 4.4 Add expand/full-screen and open-in-new-tab controls without trusting site messages for layout.
- [x] 4.5 Update run-detail tests for iframe attributes, site state, Markdown fallback, active state, and no-output state.
- [x] 4.6 Update test fixtures to include an `index.html` artifact and a site URL.
- [x] 4.7 Run frontend lint, tests, typecheck, and production build.

## 5. Integration, security, and documentation

- [x] 5.1 Create a deterministic rich-site fixture containing HTML, CSS, JavaScript, an image, and an equation.
- [x] 5.2 Update the mock/smoke harness to produce or assert a site and verify the iframe URL and assets.
- [x] 5.3 Rebuild `homebase/agent-runtime:0.1.0` and confirm the image contains the new prompt/fallback behavior.
- [x] 5.4 Run the full smoke test against the rebuilt image and verify response capture, site serving, logs, and deletion.
- [x] 5.5 Verify in a real browser that site JavaScript cannot access the parent DOM, app cookies, or app storage.
- [x] 5.6 Verify the equation, image, and dynamic-graphics fixture render inside the iframe.
- [x] 5.7 Verify that opening the site in a new tab remains sandboxed and cannot access app storage.
- [x] 5.8 Update `docs/setup.md` with the site output contract, CSP/sandbox behavior, capture limits, fallback, and troubleshooting.
- [x] 5.9 Update the README and any API notes that still describe `response.md` as the primary output.
- [x] 5.10 Run the full test suite, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `openspec validate --strict`.
- [x] 5.11 Scan the repository and runtime image for tokens/secrets and confirm no site assets are baked into the image.

## 6. Compatibility and release checks

- [x] 6.1 Verify a legacy run with only `response.md` still renders the Markdown fallback.
- [x] 6.2 Verify a run with a missing or skipped `index.html` fails with the expected missing/oversized-site error.
- [x] 6.3 Confirm backend and runtime image must be upgraded together and document the rollback procedure.
- [x] 6.4 Complete the manual acceptance checklist for site preview, fallback, security, and limits.
