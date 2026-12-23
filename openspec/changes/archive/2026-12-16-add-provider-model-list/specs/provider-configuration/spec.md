## ADDED Requirements

### Requirement: Provider model discovery

The backend SHALL expose `GET /api/settings/provider/models` using the stored provider base URL and API key. It MUST parse model ids from an OpenAI-compatible `/models` response (`data[].id`, `models[]`, or a string array), sort them, remove duplicates, and return an empty list when the provider lists none. Request failures MUST return an actionable error without exposing the API key or token.

#### Scenario: List provider models

- **WHEN** provider settings are configured and the user requests the models endpoint
- **THEN** the backend calls `<base_url>/models` with the stored key
- **AND** returns the sorted unique model ids

#### Scenario: Provider lists no models

- **WHEN** the provider returns an empty or unrecognized body
- **THEN** the endpoint returns an empty list
- **AND** the console allows manual model entry

#### Scenario: Provider error

- **WHEN** the provider rejects the request or is unreachable
- **THEN** the endpoint returns an error with the HTTP status or request failure
- **AND** the response contains no API key
