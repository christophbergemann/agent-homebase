## Why

Agent Homebase currently has no authentication and is intended for loopback-only use. Users want to reach it from other devices on their private Tailscale network without adopting a full identity provider. A single shared credential plus an explicit exposure mode provides a small, understandable access boundary for this single-user tool.

## What Changes

- Add optional single-user HTTP Basic authentication for every route, including the SPA, API, site previews, artifacts, and health checks.
- Add an explicit exposed mode (`--expose`, `HOMEBASE_EXPOSE=true`, or `-Expose` on the start/dev scripts).
- When exposed, default the bind to `0.0.0.0:8080` and require a password of at least 12 characters.
- Refuse to bind to a non-loopback address or enable exposed mode without a password.
- Allow `HOMEBASE_BIND` to target a specific Tailscale address.
- Keep loopback development unchanged when no password is configured.
- Add startup scripts `start.ps1` and a `-Expose` switch for `dev.ps1`.

## Capabilities

### New Capabilities

- `access-control`: Single-user Basic auth, exposed-mode startup rules, bind validation, and Tailscale deployment guidance.

### Modified Capabilities

- None.

## Impact

- **Configuration**: `HOMEBASE_EXPOSE`, `HOMEBASE_AUTH_USERNAME`, `HOMEBASE_AUTH_PASSWORD`, and bind defaults.
- **Backend**: auth middleware across all routes, startup validation, `--expose` argument, and non-secret startup logging.
- **Scripts**: `scripts/start.ps1` and `scripts/dev.ps1 -Expose`.
- **Docs**: Tailscale setup, credential handling, and security caveats.
- **Tests**: Basic auth success/failure, route protection, config/expose behavior, and script syntax.
- No database schema change; credentials remain environment/`.env` configuration for this single-user release.
