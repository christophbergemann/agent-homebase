## Why

Complex generated sites failed to load in the preview. The iframe is sandboxed without same-origin, so its document has an opaque origin; ES module scripts and local fetches were blocked with CORS errors because site responses lacked `Access-Control-Allow-Origin`. The CSP also blocked all `fetch`/XHR, including files packaged with the site.

## What Changes

- Add `Access-Control-Allow-Origin: *`, allowed methods/headers, and `Cross-Origin-Resource-Policy: cross-origin` to site responses so module scripts and local fetches work from the opaque sandbox origin.
- Relax the site CSP from `connect-src 'none'` to `connect-src 'self'`, permitting requests to the site's own files while still blocking external hosts.
- Tell the agent it may fetch bundled files, while external network calls remain blocked.
- Add header tests and verify a real module-based 3D application in both the iframe and a new tab.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `run-site-preview`: Site security headers now permit sandboxed module loading and local fetches.

## Impact

- **Backend**: `build_site_response` headers and `SITE_CSP`.
- **Runtime**: system prompt guidance about local fetches.
- **Docs**: preview security notes and troubleshooting.
- **Security**: the sandbox still has no same-origin access, no credentials, and no external network; CORS applies only to public site bytes.
