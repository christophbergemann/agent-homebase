## Why

The provider default model and per-turn overrides were free-text fields, which makes provider-specific model ids hard to discover and easy to mistype. The provider exposes its available models at `/models`.

## What Changes

- Add `GET /api/settings/provider/models`, resolving the stored base URL and key and returning sorted unique model ids from the OpenAI-compatible `/models` response.
- Never expose the provider key in the response or error text.
- Replace the Settings default-model field with a dropdown populated from that endpoint; include the current id if it is absent, and fall back to manual entry when discovery fails.
- Add a **Refresh models** action.
- Use the same list for the session composer's model override, with **Provider default** first.
- Keep manual entry available before the first provider save and on discovery errors.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `provider-configuration`: Provider model discovery endpoint.
- `web-console`: Model dropdowns in Settings and the session composer.

## Impact

- **Backend**: provider model listing and parsing, new authenticated route, unit test for parsing.
- **Frontend**: model query hook, Settings dropdown with refresh/fallback, session override dropdown.
- **No database or configuration changes.**
