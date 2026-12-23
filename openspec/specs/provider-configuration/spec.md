# Provider Configuration Specification

## Purpose
Configure and test the OpenAI-compatible provider used by runs, including secure API key storage and per-run propagation.

## Requirements
### Requirement: Provider settings

The system SHALL store a single active provider configuration consisting of an OpenAI-compatible base URL, a default model identifier, and an API key. Creating or updating the configuration MUST persist it with an update timestamp and MUST apply it to subsequent runs.

#### Scenario: Save provider settings

- **WHEN** the user saves a base URL, model, and API key
- **THEN** the system persists them as the active configuration
- **AND** subsequent run creation uses the saved model by default

#### Scenario: Update without replacing the key

- **WHEN** the user updates the base URL or model without supplying a new key
- **THEN** the existing key remains in use
- **AND** the configuration's update timestamp changes

### Requirement: API key secrecy

The system SHALL encrypt the API key at rest using authenticated encryption and MUST NOT return the key value through any API response. Responses MUST expose only whether a key is set, a masked hint, and the update timestamp. The key MUST NOT appear in logs, run events, container labels, or command lines.

#### Scenario: Read settings without exposing the key

- **WHEN** the user requests the provider configuration
- **THEN** the response indicates that a key is configured and includes a masked hint
- **AND** the plaintext key is absent from the response

#### Scenario: Key never appears in logs

- **WHEN** the backend logs a provider test or a run start
- **THEN** the log entry contains no plaintext API key

### Requirement: Settings validation

The system SHALL validate provider input. The base URL MUST be an absolute `http` or `https` URL, the model MUST be non-empty, and an API key MUST be present on first configuration. Invalid input MUST be rejected without replacing the stored configuration.

#### Scenario: Reject an invalid URL

- **WHEN** the user submits a base URL that is not absolute or does not use `http`/`https`
- **THEN** the system rejects the request with a validation error
- **AND** the previous configuration remains active

#### Scenario: Require a key on first save

- **WHEN** no provider configuration exists and the user submits settings without a key
- **THEN** the system rejects the request with a validation error

### Requirement: Connection test

The system SHALL provide a connection test that sends a minimal chat-completions request to the configured endpoint using the stored API key. The test MUST time out, MUST report success or a safe error message, and MUST NOT persist the test result as run state.

#### Scenario: Successful connection test

- **WHEN** the user runs the test against a reachable endpoint that accepts the key and model
- **THEN** the system reports success and the measured latency

#### Scenario: Failed connection test

- **WHEN** the endpoint is unreachable, rejects the key, or returns an error status
- **THEN** the system reports failure with the status code or a sanitized error message
- **AND** the response does not reveal the API key

#### Scenario: Test timeout

- **WHEN** the endpoint does not respond within the configured timeout
- **THEN** the system reports a timeout failure

### Requirement: Default endpoint

The frontend SHALL prefill the base URL with `https://api.trustedtokens.eu/v1` when no configuration exists. The value MUST remain editable, MUST be stored verbatim, and the backend MUST trim a trailing slash before appending request paths.

#### Scenario: Prefill the default

- **WHEN** the user opens provider settings with no saved configuration
- **THEN** the base URL field is prefilled with `https://api.trustedtokens.eu/v1`
- **AND** the user can replace it before saving

#### Scenario: Normalize the request path

- **WHEN** the stored base URL ends with a slash
- **THEN** the backend removes the trailing slash before appending `/chat/completions`

### Requirement: Propagation to runs

The backend SHALL inject the active provider configuration into each run container as environment variables and SHALL snapshot the effective model on the run. Changes to provider settings MUST NOT alter runs that are already active or finished.

#### Scenario: New run uses current settings

- **WHEN** a run is created after the provider settings changed
- **THEN** the new container receives the current base URL, key, and model

#### Scenario: In-flight run keeps its snapshot

- **WHEN** the provider settings change while a run is active
- **THEN** the active run's container configuration and model snapshot are unchanged

### Requirement: Key rotation

The system SHALL allow replacing the stored API key while preserving the base URL and model. After rotation, new runs MUST use the new key and the previous key MUST no longer be used by the backend.

#### Scenario: Replace the key

- **WHEN** the user saves a new API key
- **THEN** the stored ciphertext is replaced
- **AND** the next run's container receives the new key

### Requirement: Configuration prerequisite

The system SHALL refuse to create a run when no provider configuration is stored. The rejection MUST identify that provider settings are required and MUST provide a path to configure them.

#### Scenario: Block runs without configuration

- **WHEN** the user attempts to create a run with no saved provider configuration
- **THEN** the system rejects the request
- **AND** the error states that provider settings must be configured first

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
