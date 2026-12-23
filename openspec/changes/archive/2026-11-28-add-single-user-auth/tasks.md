## 1. Authentication

- [x] 1.1 Add a Basic auth middleware that protects every route when enabled and returns a `WWW-Authenticate` challenge.
- [x] 1.2 Allow CORS `OPTIONS` preflight without credentials.
- [x] 1.3 Add constant-time credential comparison and unit tests.
- [x] 1.4 Wire optional auth state through `AppState` and the router.

## 2. Configuration and exposure

- [x] 2.1 Add `HOMEBASE_EXPOSE`, `HOMEBASE_AUTH_USERNAME`, and `HOMEBASE_AUTH_PASSWORD` configuration.
- [x] 2.2 Default the bind to `0.0.0.0:8080` in exposed mode and override a loopback bind.
- [x] 2.3 Require a 12+ character password and a valid username whenever auth is enabled or the bind is external.
- [x] 2.4 Fail startup with actionable errors instead of serving externally without credentials.
- [x] 2.5 Add the backend `--expose` argument and non-secret startup logging.

## 3. Scripts and documentation

- [x] 3.1 Add `scripts/start.ps1` with an `-Expose` switch.
- [x] 3.2 Add an `-Expose` switch to `scripts/dev.ps1`.
- [x] 3.3 Document credentials, exposed mode, Tailscale bind guidance, and transport security in `docs/setup.md` and `README.md`.
- [x] 3.4 Add commented auth/expose entries to `backend/.env.example`.

## 4. Verification

- [x] 4.1 Add route tests for missing, correct, and incorrect Basic credentials.
- [x] 4.2 Verify static SPA routes are protected and CORS preflight remains usable.
- [x] 4.3 Start an exposed test instance and verify unauthorized `401` and authorized `200`.
- [x] 4.4 Run backend formatting, clippy, and the full test suite.
- [x] 4.5 Parse-check both PowerShell startup scripts.
- [x] 4.6 Run `openspec validate add-single-user-auth --strict`.
