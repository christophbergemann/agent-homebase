## MODIFIED Requirements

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
