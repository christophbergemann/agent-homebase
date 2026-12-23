## 1. Hosting headers

- [x] 1.1 Add permissive CORS and cross-origin resource policy headers to every site response.
- [x] 1.2 Change the site CSP to `connect-src 'self'` while keeping external network blocked.
- [x] 1.3 Update the header tests.

## 2. Guidance and docs

- [x] 2.1 Tell the runtime that bundled site files may be fetched but external requests are blocked.
- [x] 2.2 Update the preview security notes and troubleshooting.

## 3. Verification

- [x] 3.1 Confirm a real module-based site (Three.js gear generator) renders in the iframe and a new tab with no console or network errors.
- [x] 3.2 Confirm a local `fetch` from the sandboxed site succeeds.
- [x] 3.3 Run backend tests and rebuild.
