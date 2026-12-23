## 1. Backend

- [x] 1.1 Add provider `/models` lookup using the stored base URL and key.
- [x] 1.2 Parse `data[].id`, `models[]`, and string arrays; sort and dedupe.
- [x] 1.3 Expose `GET /api/settings/provider/models` and never return the key.
- [x] 1.4 Add a parsing unit test.

## 2. Console

- [x] 2.1 Add a provider models query and invalidation/refresh behavior.
- [x] 2.2 Replace the Settings default-model input with a dropdown and manual fallback.
- [x] 2.3 Replace the session model override with a dropdown with Provider default first.
- [x] 2.4 Keep current model ids visible when the provider does not list them.
- [x] 2.5 Update frontend mocks/tests.

## 3. Verification and docs

- [x] 3.1 Confirm the live provider returns models and the dropdowns populate.
- [x] 3.2 Run backend/frontend tests and builds.
- [x] 3.3 Update `docs/setup.md`.
