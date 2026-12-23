# access-control Specification

## Purpose
TBD - created by archiving change add-single-user-auth. Update Purpose after archive.
## Requirements
### Requirement: Single-user Basic authentication

When authentication is enabled, the system SHALL require a valid HTTP Basic `Authorization` header for every route, including the SPA, API, static assets, site previews, artifacts, and health checks. Invalid or missing credentials MUST return `401 Unauthorized` with a `WWW-Authenticate: Basic` challenge. CORS `OPTIONS` preflight requests MAY pass without credentials. When no password is configured on a loopback bind, authentication MUST remain disabled.

#### Scenario: Reject an unauthenticated request

- **WHEN** auth is enabled and a request has no `Authorization` header
- **THEN** the system returns `401` with a Basic auth challenge
- **AND** no application route runs

#### Scenario: Accept valid credentials

- **WHEN** auth is enabled and the request carries the configured username and password
- **THEN** the request proceeds normally

#### Scenario: Reject wrong credentials

- **WHEN** auth is enabled and the username or password is wrong
- **THEN** the system returns `401`
- **AND** the response does not reveal which value was wrong

#### Scenario: Protect static and preview routes

- **WHEN** auth is enabled
- **THEN** the SPA document, site iframe routes, artifacts, and health endpoint all require credentials

#### Scenario: Local loopback remains open without a password

- **WHEN** the bind is loopback and no auth password is configured
- **THEN** requests are allowed without credentials

### Requirement: Credential configuration and validation

The system SHALL read a single username from `HOMEBASE_AUTH_USERNAME` (default `admin`) and a password from `HOMEBASE_AUTH_PASSWORD`. Authentication MUST be enabled whenever a password is configured. An enabled password MUST contain at least 12 characters, and the username MUST be non-empty and free of `:`. Startup MUST fail with an actionable error when auth is required but the password is missing or invalid. The password MUST NOT appear in startup logs or debug formatting.

#### Scenario: Reject a short password

- **WHEN** auth is enabled with a password shorter than 12 characters
- **THEN** startup fails with an actionable error

#### Scenario: Reject an invalid username

- **WHEN** auth is enabled with an empty username or a username containing `:`
- **THEN** startup fails with an actionable error

#### Scenario: Keep the password out of logs

- **WHEN** the backend starts with auth enabled
- **THEN** startup logs report only that auth is enabled and the bind address
- **AND** do not include the username's password

### Requirement: Exposed mode and bind safety

The system SHALL support exposed mode through `HOMEBASE_EXPOSE=true`, the `--expose` backend argument, or the `-Expose` script switch. Exposed mode MUST default the bind to `0.0.0.0:8080` and MUST override an explicitly loopback `HOMEBASE_BIND` to `0.0.0.0` on the same port. A non-loopback bind MUST require authentication even if exposed mode is not set. Startup MUST fail rather than serve externally without a password.

#### Scenario: Expose with the flag

- **WHEN** the backend starts with `--expose` and a valid password
- **THEN** it binds externally according to the expose rules
- **AND** all routes require Basic auth

#### Scenario: Refuse external binding without a password

- **WHEN** exposed mode is enabled or the bind is non-loopback and no password is configured
- **THEN** startup fails with an actionable error
- **AND** no listener is opened

#### Scenario: Keep an explicit Tailscale bind

- **WHEN** `HOMEBASE_BIND` names a non-loopback address such as a Tailscale IP
- **THEN** the backend binds that address
- **AND** requires authentication

### Requirement: Exposed startup helpers

The project SHALL provide a production start script with an expose switch and a development script with an expose switch. Both MUST communicate that a password is required before starting the backend.

#### Scenario: Start production exposed

- **WHEN** the user runs `scripts/start.ps1 -Expose`
- **THEN** the backend is started with the expose flag
- **AND** the script warns that `HOMEBASE_AUTH_PASSWORD` is required

#### Scenario: Start development exposed

- **WHEN** the user runs `scripts/dev.ps1 -Expose`
- **THEN** the backend process inherits `HOMEBASE_EXPOSE=true`
- **AND** the script warns that `HOMEBASE_AUTH_PASSWORD` is required

