## Context

The backend currently binds `127.0.0.1:8080` by default and has no authentication. The user wants to keep a single-user model but expose the app on Tailscale. Full OIDC is unnecessary; the goal is a minimal access boundary plus an explicit opt-in to external binding.

## Goals / Non-Goals

**Goals:**

- One username/password configured by environment or `backend/.env`.
- HTTP Basic auth on every route when enabled.
- An explicit expose flag that cannot accidentally run without a password.
- A safe loopback default and a documented Tailscale bind option.

**Non-Goals:**

- Multiple users, roles, invitations, password reset, or user CRUD.
- OIDC/OAuth, sessions, cookies, MFA, or account recovery.
- TLS termination inside the backend; Tailscale or a trusted reverse proxy provides transport encryption.
- Database-backed credentials or a password-change UI in this change.

## Decisions

### 1. HTTP Basic auth at the router boundary

A middleware wraps the entire router after the SPA fallback is attached. If auth is enabled, every request except CORS `OPTIONS` preflight must carry a valid `Authorization: Basic ...` header. This protects the SPA, API, static assets, site previews, artifacts, and health checks with one rule.

The browser's native Basic prompt is the login UI. Credentials are held by the browser for the realm. Successful auth does not require a session table or cookie.

Alternatives:
- **Cookie login page**: better logout UX, but more state, CSRF handling, and UI work for a single user.
- **Bearer token**: poor browser ergonomics and would require custom fetch plumbing.
- **Reverse-proxy-only auth**: leaves the app unprotected if the proxy is bypassed or misconfigured.

### 2. Expose mode is an explicit startup flag

`HOMEBASE_EXPOSE=true`, the backend `--expose` argument, or `scripts/start.ps1 -Expose` enables exposed mode. In this mode:

- The default bind becomes `0.0.0.0:8080`.
- A loopback `HOMEBASE_BIND` is overridden to `0.0.0.0` on the same port, so `-Expose` cannot silently do nothing.
- `HOMEBASE_AUTH_PASSWORD` is required.
- Startup logs the bind and warns that external access is enabled.

A non-loopback bind without expose mode also requires auth, so setting `HOMEBASE_BIND` directly is safe by default.

Alternatives:
- **Separate boolean for auth and expose**: more knobs and more invalid combinations.
- **Default to all interfaces**: unsafe for existing users.

### 3. Credentials stay in environment configuration

`HOMEBASE_AUTH_USERNAME` defaults to `admin`; `HOMEBASE_AUTH_PASSWORD` must be at least 12 characters when auth is enabled. `backend/.env` is git-ignored. The configuration type deliberately does not implement `Debug`, and the auth type does not either, so accidental `{:?}` logging cannot expose the password.

No database schema change and no password-change UI in v1. Changing credentials requires editing `.env` and restarting.

Alternatives:
- **Hashed password in SQLite**: stronger at-rest posture, but adds a hash dependency, a credential provisioning command, and a settings surface. Deferred until multi-user or remote administration is needed.
- **Generated one-time password in logs**: leaks into logs and is awkward to retrieve.

### 4. CORS preflight is not authenticated

`OPTIONS` requests bypass Basic auth so browser preflight can succeed when an explicit CORS origin is configured. Preflight returns no application data. All actual requests are authenticated.

### 5. Tailscale guidance

The docs recommend binding to the Tailscale address from `tailscale ip -4` (for example `100.64.0.10:8080`) instead of `0.0.0.0` when the host also has untrusted network interfaces. Tailscale encrypts traffic between tailnet devices. Basic auth is not a substitute for TLS on an untrusted LAN; users should use Tailscale Serve or a TLS reverse proxy in that case.

## Risks / Trade-offs

- **Basic auth sends credentials with each request** → Tailscale encrypts the transport; document not to expose on an untrusted LAN without TLS.
- **No logout** → closing the browser/clearing site credentials ends the session; acceptable for a single-user tool.
- **Password in `.env`** → file is git-ignored and excluded from logs; hashed DB storage is a future enhancement.
- **`-Expose` overrides loopback** → documented; users who intentionally want loopback while setting the expose flag should omit the flag.
- **Browser prompt instead of a styled login page** → native, reliable, and minimal for this scope.
- **All routes including health are protected** → external health checks need credentials; intentional to avoid leaking host status.

## Migration Plan

1. Deploy the backend and scripts.
2. Existing loopback users need no changes.
3. To expose, add `HOMEBASE_AUTH_PASSWORD` to `backend/.env` and start with `--expose`/-Expose.
4. Rollback by restarting without the expose flag; no database changes are involved.

## Open Questions

No blocking decisions remain for v1.
