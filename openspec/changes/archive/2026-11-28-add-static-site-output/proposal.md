## Why

Runs currently surface a Markdown file, which cannot faithfully present equations, images, or interactive graphics even when the agent produced something richer. Agents already have filesystem tools, so letting them build a real static website — and previewing it in a sandboxed iframe — gives users a faithful, self-contained result without adding new agent integrations.

## What Changes

- Change the primary run output from `output/response.md` to a static website rooted at `output/index.html`, with relative CSS, JS, images, fonts, and other assets under `output/`. **BREAKING** for clients and UI flows that treat `response.md` as the primary response.
- Update the runtime prompt so the agent is required to build a self-contained static site that demonstrates the result — including math, images, SVG/canvas/WebGL, and client-side interactivity where useful.
- If the agent produces no `index.html`, the harness writes a minimal HTML fallback containing the final assistant message, so runs still complete with a readable result.
- Capture `index.html` and its assets through the existing output manifest, and keep `result.json`, transcript, trace, logs, cancellation, and artifact downloads unchanged.
- Serve captured sites inline through a dedicated run-site endpoint with correct content types, traversal protection, and an iframe-safe security policy. Sites are untrusted content and must never execute in the application's origin or be able to read app cookies, storage, or the parent DOM.
- Replace the run detail's embedded Markdown response with a responsive sandboxed iframe preview, plus open-in-new-tab/full-screen and a clear fallback to the Markdown response or artifact list when no site exists.
- Keep the existing size limits; a site that exceeds them is handled like any other captured output.
- Out of scope: server-side rendering, a site build toolchain, post-run editing, and arbitrary external network integrations. Remote assets/CDNs are the agent's responsibility and may be restricted by the site security policy.

## Capabilities

### New Capabilities

- `run-site-preview`: Serve a run's captured static site inline and embed it safely in the console, including sandboxing, content-type handling, path safety, fallback behavior, and site availability.

### Modified Capabilities

- `run-output-capture`: The primary output contract becomes a static site (`index.html` plus assets); missing-output handling, capture requirements, and inline retrieval behavior change, while artifact manifests and download safety remain.
- `runtime-harness`: The prompt/output instructions and fallback behavior change from writing `response.md` to producing a site, with a minimal HTML fallback when the agent produced only a final message.

## Impact

- **Backend**: primary-output detection in capture/finalization, a new inline site-serving route, security headers/CSP, traversal and symlink protection, and tests for missing/oversized sites.
- **Frontend**: run detail replaces the Markdown renderer with a sandboxed iframe, handles empty/blocked/failed site states, and provides an open-in-new-tab action.
- **Runtime**: prompt changes, fallback HTML generation, output-contract tests, and documentation updates.
- **Specs and verification**: delta specs for `run-output-capture` and `runtime-harness`, plus a new `run-site-preview` spec; the mock provider and smoke test need a site-producing fixture.
- **No database migration or new infrastructure**: SQLite schema, container execution, provider settings, and Docker orchestration remain unchanged.
