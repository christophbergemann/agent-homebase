# Runtime Harness Specification

## Purpose
Package the headless agent runtime, its input and output contracts, private package sourcing, image build, and failure behavior.

## Requirements
### Requirement: Headless run mode

The runtime harness SHALL provide a non-interactive `run` mode that starts the agent loop, processes exactly one prompt, writes its results, and exits. It MUST NOT require inbound network access or a published port.

#### Scenario: Complete a single run

- **WHEN** the container starts in `run` mode with a valid input file
- **THEN** the harness creates a session, sends the prompt, waits for the loop to finish, writes the output files, and exits

#### Scenario: No listening port

- **WHEN** a run container is started by the backend
- **THEN** the harness does not listen on a network port
- **AND** the container publishes no ports

### Requirement: Input contract

The harness SHALL read its input from the JSON file named by `HOMEBASE_INPUT_PATH`. The file MUST contain a non-empty prompt and MAY contain a model override and run identifier. Missing or invalid input MUST cause an immediate failure recorded in `result.json`.

#### Scenario: Read a valid input

- **WHEN** the input file contains a prompt and model
- **THEN** the harness uses that prompt and requests that model for the run

#### Scenario: Reject invalid input

- **WHEN** the input file is missing, unreadable, or has an empty prompt
- **THEN** the harness writes a failed `result.json` if the output directory is available
- **AND** exits with a non-zero code

### Requirement: Output contract

The harness SHALL write `response.md`, `result.json`, and, when available, `transcript.json` and `trace.json` under the workspace output directory. Writes MUST be atomic. The final assistant message MUST be used as the response only when the agent did not write `response.md` itself.

#### Scenario: Write the fallback response

- **WHEN** the agent finishes with a final assistant message and `output/response.md` does not exist
- **THEN** the harness writes the message to `output/response.md`

#### Scenario: Preserve an agent-written response

- **WHEN** `output/response.md` already exists when the loop finishes
- **THEN** the harness leaves that file unchanged

#### Scenario: Export the transcript

- **WHEN** the loop finishes and the runtime exposes a session state export
- **THEN** the harness writes it to `output/transcript.json`

### Requirement: Tool and integration surface

The harness SHALL provide only the built-in local tools required to read and write the workspace. It MUST NOT enable MCP servers, skill directories, web fetch, or toolchain pre-warming in v1.

#### Scenario: No external integrations

- **WHEN** a run container starts
- **THEN** no MCP server is configured
- **AND** no skill directory is loaded
- **AND** the pre-warm step is disabled

#### Scenario: Write access to the workspace

- **WHEN** the agent chooses to write its response
- **THEN** the built-in write tool can create files under the mounted workspace

### Requirement: Provider and model wiring

The harness SHALL configure the underlying runtime for an OpenAI-compatible provider using the `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `AGENT_PROVIDER_ID=openai-compatible`, and `AGENT_MODEL` environment variables. A model override in the input MUST take precedence over `AGENT_MODEL` for that run.

#### Scenario: Use the configured provider

- **WHEN** the harness starts with `AGENT_PROVIDER_ID=openai-compatible`
- **THEN** model requests are sent to the configured `OPENAI_BASE_URL` with the configured key

#### Scenario: Apply a per-run model

- **WHEN** the input contains a model override
- **THEN** that model is used instead of the environment default

### Requirement: Private package consumption

The harness SHALL consume `@playspawn-games/agent-runtime-base` at exactly version `0.1.0` from GitHub Packages. The repository MUST contain only scoped registry routing and an environment-variable token reference; no token value may be committed, and the lockfile MUST pin the resolved package version.

#### Scenario: Install from the private registry

- **WHEN** dependencies are installed with `NODE_AUTH_TOKEN` set and a valid token
- **THEN** npm resolves the package from `https://npm.pkg.github.com`
- **AND** installs version `0.1.0`

#### Scenario: No committed token

- **WHEN** the repository is inspected
- **THEN** `.npmrc` contains `${NODE_AUTH_TOKEN}` rather than a token value
- **AND** the lockfile pins `0.1.0`

### Requirement: Runtime image build

The harness SHALL be packaged as a container image tagged `homebase/agent-runtime:0.1.0`. The image MUST be built in multiple stages, MUST install dependencies with the token supplied as a BuildKit secret, MUST run as a non-root user, and MUST NOT contain the token in any layer or environment variable.

#### Scenario: Build with a secret

- **WHEN** the image is built with the token secret supplied
- **THEN** dependency installation succeeds
- **AND** the resulting image contains no token in its layers, history, or environment

#### Scenario: Run unprivileged

- **WHEN** the image runs
- **THEN** the process runs under a non-root user
- **AND** only the mounted workspace and temporary filesystem are writable

### Requirement: Failure reporting and exit codes

The harness SHALL exit with code `0` only when the loop completed and the output contract was written. It MUST exit non-zero for configuration, provider, or runtime failures, and MUST record a human-readable error in `result.json` whenever the output directory is writable.

#### Scenario: Report a provider failure

- **WHEN** the provider rejects requests or cannot be reached
- **THEN** the harness records the failure in `result.json`
- **AND** exits non-zero

#### Scenario: Successful exit

- **WHEN** the loop finishes and the output files are written
- **THEN** the harness exits with code `0`

### Requirement: Cancellation behavior

On `SIGTERM`, the harness SHALL make a best-effort attempt to write a `cancelled` result and exit promptly within the grace period. The backend MAY kill the container if the harness does not exit in time.

#### Scenario: Graceful termination

- **WHEN** the container receives `SIGTERM` during a run
- **THEN** the harness attempts to write `result.json` with status `cancelled`
- **AND** exits within the grace period when possible

### Requirement: Development serve mode

The harness SHALL provide a `serve` mode exposing the underlying OpenCode-compatible HTTP contract for local debugging. This mode MUST NOT be used by the backend for v1 runs.

#### Scenario: Start serve mode manually

- **WHEN** a developer starts the harness in `serve` mode
- **THEN** it listens on the configured host and port
- **AND** run containers created by the backend continue to use `run` mode
