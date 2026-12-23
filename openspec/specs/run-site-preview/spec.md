# Run Site Preview Specification

## Purpose
Serve a run's captured static site inline and embed it safely in the console, including sandboxing, scoped asset serving, path safety, and fallback states.

## Requirements

### Requirement: Site availability

A run's site SHALL be available only when the run is terminal and its artifact manifest contains a non-skipped `index.html`. Active runs and runs without a captured site entry MUST NOT expose site content.

#### Scenario: Site available after completion

- **WHEN** a run has reached a terminal status and its manifest contains a non-skipped `index.html`
- **THEN** the run's site is available for preview and direct retrieval

#### Scenario: No site while running

- **WHEN** the run is still active
- **THEN** the site endpoint does not serve content
- **AND** the run detail shows a waiting state instead of an iframe

#### Scenario: Missing or skipped entry

- **WHEN** a terminal run has no `index.html` in its manifest, or the entry is marked skipped
- **THEN** the run's site is unavailable
- **AND** site requests return not-found

### Requirement: Inline site serving

The backend SHALL serve captured site files at `GET /api/runs/{id}/site` and `GET /api/runs/{id}/site/{*path}` with the stored bytes and without `Content-Disposition: attachment`. It MUST serve only files present in the run's artifact manifest that are not marked skipped.

#### Scenario: Root request serves the entry

- **WHEN** the user requests `/api/runs/{id}/site` for a completed run with `index.html`
- **THEN** the system returns the captured `index.html` bytes
- **AND** the response is served inline

#### Scenario: Asset request serves captured bytes

- **WHEN** the user requests a captured CSS, JavaScript, image, font, or other asset
- **THEN** the system returns that file's captured bytes
- **AND** the response does not use an attachment disposition

#### Scenario: Unlisted file is not served

- **WHEN** the requested path is not present in the run's artifact manifest
- **THEN** the system returns not-found
- **AND** no file bytes are returned

#### Scenario: Active run is rejected

- **WHEN** the user requests the site for a run that is still active
- **THEN** the system rejects the request with a conflict
- **AND** no site bytes are returned

### Requirement: Site path resolution

The system SHALL resolve a site path to an exact manifest file, a directory's `index.html`, or the root `index.html` for an extensionless path that does not name a file. It MUST reject absolute paths, `..` segments, backslashes, NUL bytes, and any resolved path outside the output root. A missing path with a file extension MUST return not-found.

#### Scenario: Directory index

- **WHEN** the user requests a directory that contains a captured `index.html`
- **THEN** the system serves that directory's `index.html`

#### Scenario: Extensionless route fallback

- **WHEN** the user requests an extensionless path that names no captured file
- **THEN** the system serves the root `index.html` so client-side routing can handle the route

#### Scenario: Missing asset with extension

- **WHEN** the user requests a missing path that has a file extension, such as `missing.js`
- **THEN** the system returns not-found
- **AND** does not substitute the root `index.html`

#### Scenario: Traversal attempt

- **WHEN** the requested path contains `..`, an absolute path, a backslash, or resolves outside the output directory
- **THEN** the system rejects the request
- **AND** no file bytes are returned

### Requirement: Sandboxed preview

The frontend SHALL embed the run's site in an iframe with `sandbox="allow-scripts allow-downloads"` and `referrerPolicy="no-referrer"`. It MUST NOT grant same-origin, top-navigation, popup, or form capabilities. It MUST allow user-initiated downloads. The site MUST NOT be able to access the parent DOM, application cookies, or application storage.

#### Scenario: Iframe is sandboxed

- **WHEN** the run detail renders an available site
- **THEN** the iframe uses `allow-scripts allow-downloads` and the referrer attribute
- **AND** the iframe has no same-origin permission

#### Scenario: Site downloads work

- **WHEN** the user activates a download link or export in the site
- **THEN** the browser may save the generated file
- **AND** the sandbox still prevents access to application cookies and storage

#### Scenario: Site cannot reach the app

- **WHEN** site JavaScript attempts to read the parent frame, cookies, or application storage
- **THEN** the browser blocks the access
- **AND** the site continues to run in an opaque sandboxed origin

#### Scenario: New tab remains sandboxed

- **WHEN** the user opens the site in a new tab
- **THEN** the response security policy keeps the document sandboxed with scripts and downloads
- **AND** the site still cannot access application storage

### Requirement: Site security headers

Every site response SHALL include a content security policy that sandboxes the document to scripts only, permits requests to files packaged with the site, blocks external network requests, blocks form submissions and base-URI changes, and permits framing only by the application. Because the sandboxed document has an opaque origin, site responses MUST also include `Access-Control-Allow-Origin: *`, `Access-Control-Allow-Methods: GET, HEAD, OPTIONS`, `Access-Control-Allow-Headers: *`, and `Cross-Origin-Resource-Policy: cross-origin` so module scripts and local fetches work. All site responses MUST include `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, and `Cache-Control: no-store`.

#### Scenario: Module scripts load in the sandbox

- **WHEN** a site uses ES module scripts or import maps from its own captured files
- **THEN** the browser loads them from the opaque sandbox origin
- **AND** no CORS error is reported

#### Scenario: Local data fetch succeeds

- **WHEN** site JavaScript fetches a file packaged with the site, such as `data/presets.json`
- **THEN** the request succeeds
- **AND** the response carries the site CORS headers

#### Scenario: External network is blocked

- **WHEN** site JavaScript attempts to fetch an external URL
- **THEN** the content security policy blocks the request
- **AND** no external data is loaded

#### Scenario: HTML policy

- **WHEN** the system serves `index.html`
- **THEN** the response includes the sandboxing content security policy
- **AND** includes nosniff, no-referrer, no-store, CORS, and cross-origin resource policy headers

#### Scenario: Asset headers

- **WHEN** the system serves a site asset
- **THEN** the response includes nosniff, no-store, CORS, and cross-origin resource policy headers
- **AND** does not use an attachment disposition

### Requirement: Site content types

The system SHALL derive the content type from the captured file extension, force HTML responses to `text/html; charset=utf-8`, and serve unknown types as `application/octet-stream`. JavaScript, CSS, JSON, SVG, WebAssembly, images, and fonts MUST receive their standard content types.

#### Scenario: HTML content type

- **WHEN** the system serves an HTML file
- **THEN** the response content type is `text/html; charset=utf-8`

#### Scenario: Script and WebAssembly types

- **WHEN** the system serves `.js`, `.mjs`, or `.wasm` files
- **THEN** each response receives its standard content type

#### Scenario: Unknown extension

- **WHEN** the system serves a captured file with an unrecognized extension
- **THEN** the response content type is `application/octet-stream`

### Requirement: Site preview states

The run detail SHALL render the iframe when a site is available, a waiting placeholder while the run is active, the optional Markdown response when no site exists but `response.md` was captured, and an explicit no-output state plus the artifact list when neither exists.

#### Scenario: Site preview

- **WHEN** a terminal run has a non-skipped `index.html`
- **THEN** the run detail renders the sandboxed iframe

#### Scenario: Waiting for a run

- **WHEN** the run is active
- **THEN** the run detail shows a waiting message instead of loading a partial site

#### Scenario: Markdown fallback

- **WHEN** a terminal run has no site entry but has a non-skipped `response.md`
- **THEN** the run detail renders the Markdown response as a text fallback

#### Scenario: No output

- **WHEN** a terminal run has neither a site entry nor a text response
- **THEN** the run detail shows a no-output message
- **AND** still lists any captured artifacts

### Requirement: Preview controls

The site preview SHALL offer an open-in-new-tab action and an expand or full-screen control. It MUST NOT resize itself based on messages from the untrusted site.

#### Scenario: Open in new tab

- **WHEN** the user chooses to open the site in a new tab
- **THEN** the browser navigates to the same sandboxed site URL

#### Scenario: Expand preview

- **WHEN** the user expands the preview
- **THEN** the iframe grows to a larger viewport-relative area
- **AND** the site remains sandboxed

#### Scenario: Ignore site resize messages

- **WHEN** site JavaScript posts messages attempting to control the parent layout
- **THEN** the application does not trust those messages for sizing or navigation
