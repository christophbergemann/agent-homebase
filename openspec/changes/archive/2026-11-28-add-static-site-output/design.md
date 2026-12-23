## Context

The current run output contract is text-first: the harness instructs the agent to write `output/response.md`, falls back to the final assistant message, and the run detail page fetches that file and renders it with `react-markdown`. The backend captures `output/` into a manifest, serves artifacts as attachments, and treats a missing `response.md` as a failed run.

That contract cannot represent equations, images, or interactive graphics. The agent already has local write/shell tools and runs in an isolated container, so the cheapest way to unlock rich output is to let it author a static site. The security boundary is the hard part: untrusted HTML/JS must render for the user without gaining access to the app origin, cookies, storage, or parent DOM.

This design covers the backend capture/serving path, the harness output contract, and the run-detail iframe. It does not change container execution, provider settings, SQLite schema, or the artifact download endpoints.

## Goals / Non-Goals

**Goals:**

- Make `output/index.html` plus relative assets the primary run output.
- Let the agent use HTML, CSS, JS, SVG/canvas/WebGL, local images/fonts, and client-side math libraries.
- Serve the captured site inline for a sandboxed iframe on the run detail page.
- Keep existing artifacts, logs, cancellation, deletion, and size limits working.
- Preserve a readable fallback for runs with no site and for pre-change runs.

**Non-Goals:**

- Server-side rendering, a bundler, or a site build toolchain in the backend.
- Editing or rebuilding a site after the run.
- Multi-page routing beyond static-file resolution and an index fallback.
- A new authentication or multi-user model.
- Guaranteeing arbitrary third-party CDN libraries work offline; the site is responsible for its own assets.

## Decisions

### 1. Output contract: `index.html` is required, `response.md` becomes optional compatibility output

The harness requires a site at `output/index.html`. The prompt tells the agent to build a self-contained static site there and to use relative asset paths. If the agent produced only a final assistant message, the harness writes a minimal HTML fallback (escaped text in a `<pre>`) to `output/index.html`; it also continues to write `output/response.md` when the agent did not, so legacy consumers and the UI fallback keep working.

`result.json`, `transcript.json`, and `trace.json` keep their current shape. No database columns change: the existing artifact manifest is enough to tell whether `index.html` exists.

Alternatives:
- **Keep Markdown primary and add optional site preview**: leaves the old limitation in place for the default experience.
- **Require the agent to produce both site and Markdown**: duplicated effort and inconsistent content.
- **Store site HTML in SQLite**: wastes space and bypasses the existing manifest/limits.

### 2. Capture index first, then assets; a skipped entry fails the run

Capture explicitly processes `output/index.html` before the recursive asset walk (excluding it from the later walk). If the entry file is missing, unreadable, or skipped by the per-file limit, the run is finalized as `failed` with a missing/oversized-site error. Assets are captured normally; if the total limit is reached, remaining assets are recorded as skipped and the run can still succeed, but the site may render incompletely.

The generic "exceeding a capture limit must not fail a run" rule is narrowed: the primary entry file is required and capped; secondary assets keep the existing non-fatal behavior.

Alternatives:
- **Rely on walk order**: `index.html` could be skipped after earlier large assets consume the budget.
- **Treat a missing entry as success with a text fallback**: hides a broken primary output; the harness fallback already covers text-only runs.

### 3. Serve sites under the API origin, with a sandboxed iframe and a restrictive CSP

Add:

- `GET /api/runs/{id}/site` → the root `index.html`
- `GET /api/runs/{id}/site/{*path}` → a captured file, a directory's `index.html`, or the root `index.html` for extensionless SPA routes

Only files present in the run's artifact manifest and not marked `skipped` are served. Resolution rejects absolute paths, `..`, backslashes, NUL bytes, and any canonical path outside the output root. The route works only for terminal runs with captured output; active runs return a conflict/not-found.

Responses use `Content-Type` from the file extension (HTML forced to `text/html; charset=utf-8`), no `Content-Disposition`, and:

```text
Content-Security-Policy: sandbox allow-scripts; default-src 'none';
  script-src 'self' https: 'unsafe-inline' 'unsafe-eval' data: blob:;
  style-src 'self' https: 'unsafe-inline';
  img-src 'self' https: data: blob:;
  font-src 'self' https: data:;
  media-src 'self' https: data: blob:;
  connect-src 'none'; base-uri 'none'; form-action 'none';
  frame-ancestors 'self'
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Cache-Control: no-store
```

The frontend iframe also sets `sandbox="allow-scripts"` and `referrerPolicy="no-referrer"`. No `allow-same-origin`, top-navigation, popups, forms, or downloads. The CSP `sandbox` directive means a site opened directly in a new tab remains sandboxed, so "Open in new tab" is safe in the same way as the iframe.

External CDN **scripts/styles/fonts/images** are allowed so the agent can pull a math or graphics library; `connect-src 'none'` blocks `fetch`/XHR, so data must be embedded. This is intentional: the site cannot call arbitrary APIs or exfiltrate data. The agent can bundle assets locally instead.

Alternatives:
- **`allow-same-origin`**: gives the site the app origin and defeats the isolation.
- **Separate site origin/port**: stronger cookie separation, but adds a second listener and deployment surface; not warranted for a local single-user app with no auth cookies. Revisit if auth is added.
- **No scripts**: would block the dynamic-graphics goal.
- **CSP without `sandbox`**: a direct navigation would run at the app origin; the response-level sandbox is defense in depth.

### 4. Frontend: site preview replaces the Markdown panel, with layered fallbacks

Run detail checks the manifest for a non-skipped `index.html`:

- **Site present**: render an iframe at `/api/runs/{id}/site/` in a bordered panel, with an "Open in new tab" link and an expand/full-screen toggle. Use a viewport-relative height (`min(70vh, 48rem)`); do not auto-resize via `postMessage` because the site is untrusted.
- **Site absent, `response.md` present**: render the Markdown response under a "Text response" heading (legacy/fallback).
- **Neither**: show "No site or text response was captured" and the artifact list.

While a run is active, show a placeholder instead of loading a partial site; polling reveals the site once the run is terminal and the manifest updates. The artifact list still offers downloads for every captured file, including `index.html`.

Alternatives:
- **Render site HTML directly in React**: stored XSS in the app origin.
- **Auto-resize the iframe from site messages**: trusts untrusted content and complicates sandboxing.
- **Remove Markdown entirely**: breaks pre-change runs and text-only failures.

### 5. Harness prompt and fallback

The system prompt becomes site-first:

- Build a self-contained static site in `/workspace/output` with `index.html` as the entry point.
- Use relative paths for local assets; use an HTML/CSS/JS client-side library (bundled locally or from an allowed CDN) for equations.
- Use local images, SVG/canvas/WebGL, or client-side JS for graphics.
- Do not read or write app storage, cookies, or parent-frame state; the site is sandboxed.
- Do not include secrets or API keys in the site.
- `response.md` is optional and no longer the primary deliverable.

If no `index.html` exists after the loop, the harness writes the minimal HTML fallback and records that it used the fallback in logs (not a failure). If there is neither a site nor final text, the run fails as before.

### 6. Resolution and content types

The site route resolves paths in this order:

1. Exact manifest file.
2. If the path ends in `/` or names a directory in the manifest, `<path>/index.html`.
3. If the path is extensionless and no file exists, root `index.html` (client-side routing).
4. Otherwise 404.

MIME types come from `mime_guess`, with explicit handling for `.html`, `.js`/`.mjs`, `.css`, `.json`, `.svg`, `.wasm`, and common image/font types. Unknown types are `application/octet-stream`.

## Risks / Trade-offs

- **Untrusted HTML/JS in the app origin** → iframe `sandbox="allow-scripts"` (no same-origin), response CSP `sandbox`, `connect-src 'none'`, `form-action 'none'`, `base-uri 'none'`, no top navigation. Test that cookies/storage/parent DOM are inaccessible.
- **CSP `'self'` may not match assets under an opaque sandbox origin** → explicit asset origin can be added to the CSP if integration testing shows it; local relative assets are the primary path.
- **CDN libraries may need `fetch`/XHR** → `connect-src 'none'` blocks those; document that agents must embed data or pick libraries that work without network calls.
- **A large `index.html` or asset set can exceed limits** → capture the entry first and fail clearly if it is skipped; assets may be truncated and the UI shows the manifest.
- **SPA fallback can mask missing extensionless assets** → only fall back for extensionless paths; missing files with extensions return 404.
- **Iframe height/scroll UX can be awkward** → viewport-relative height plus expand/new-tab; no trusting site messages.
- **Old harness + new backend mismatch** → the new backend requires `index.html` for success. Upgrade the backend and runtime image together; old runs remain viewable via the Markdown fallback.
- **Same-origin subresource requests may carry host cookies** → no auth cookies exist in v1; if authentication is added, move site serving to a separate origin.
- **CSP/sandbox can break legitimate features** (popups, downloads, forms, top navigation) → intentional; document the limits and keep the artifact list/downloads available.

## Migration Plan

1. Update the harness prompt, fallback writer, and tests; rebuild `homebase/agent-runtime:0.1.0` (same tag, new digest) and verify the fallback site.
2. Add capture-entry handling and the site route to the backend; deploy backend and image together.
3. Update the run detail UI; old runs without `index.html` keep the Markdown fallback.
4. Extend the mock/smoke fixture to produce or fall back to a site, and verify:
   - HTML, CSS, JS, image, and font assets load in the iframe.
   - Inline scripts run but cannot access `window.parent`, cookies, or localStorage.
   - Traversal, skipped files, oversized entry, extensionless routes, and new-tab behavior.
5. Rollback: redeploy the previous backend and image; captured site files are inert and the old UI ignores them.

No SQLite migration is required.

## Open Questions

- Should the site be allowed to use external CDN scripts at all, or should the CSP be local-only and require bundling? This design allows `https:` assets but blocks `connect-src`; confirm against real equation/graphics libraries.
- Is a same-origin path acceptable long-term, or should site serving move to a dedicated origin once authentication/cookies exist?
- Do we want a server-side generated site thumbnail for the runs list, or is the iframe only on the detail page sufficient?
- Should `index.html` have a smaller dedicated size cap than the general 25 MB per-file limit?
