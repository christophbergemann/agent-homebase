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

The harness SHALL read its input from the JSON file named by `HOMEBASE_INPUT_PATH`. The file MUST contain a non-empty prompt and MAY contain a model override, run identifier, session identifier, and turn index. For a session turn, `HOMEBASE_STATE_PATH` points to the previous state copy; an absent or empty state means the first turn. Missing or invalid input MUST cause an immediate failure recorded in `result.json`.

#### Scenario: Read standalone input

- **WHEN** the input file contains a prompt and model without session fields
- **THEN** the harness uses that prompt and requests that model for a standalone run

#### Scenario: Read session-turn input

- **WHEN** the input file contains a prompt plus session and turn fields, and `HOMEBASE_STATE_PATH` is set
- **THEN** the harness uses those fields to resume the session turn

#### Scenario: Reject invalid input

- **WHEN** the input file is missing, unreadable, or has an empty prompt
- **THEN** the harness writes a failed `result.json` if the output directory is available
- **AND** exits with a non-zero code

### Requirement: Session state restoration and export

The harness SHALL restore prior agent state before sending a session turn and export updated state afterwards. When `HOMEBASE_STATE_PATH` names a non-empty file, the harness MUST restore that state into the runtime session before sending the prompt and MUST write the updated state atomically to `HOMEBASE_STATE_OUT` after the loop. Standalone runs without state MUST remain supported. Invalid, unsupported, or oversized state MUST cause a non-zero failure without writing a replacement state.

#### Scenario: Restore prior state

- **WHEN** a turn starts with a non-empty state file
- **THEN** the harness restores it into the runtime session before sending the new prompt

#### Scenario: Export updated state

- **WHEN** a session turn completes the loop and exports state successfully
- **THEN** the harness writes the updated state atomically to the configured state output path

#### Scenario: First turn has no state

- **WHEN** a session turn starts without a state file or with an empty state
- **THEN** the harness sends the prompt without restoring state
- **AND** still exports state when the loop succeeds

#### Scenario: Invalid state fails the turn

- **WHEN** the state file is malformed, unsupported, or exceeds the size limit
- **THEN** the harness records a failure and exits non-zero
- **AND** does not write a replacement state

#### Scenario: Standalone run skips state

- **WHEN** a standalone run has no state path configured
- **THEN** the harness does not restore or export agent state

### Requirement: Output contract

The harness SHALL write a static site entry at `output/index.html`, `result.json`, and, when available, `output/response.md`, `output/transcript.json`, and `output/trace.json` under the workspace output directory. Writes MUST be atomic. If the agent did not write `index.html`, the harness MUST write a minimal HTML fallback containing the final assistant message. The final assistant message MAY also be written to `response.md` as a secondary text artifact. If neither a site nor final text is produced, the output contract is unsatisfied.

#### Scenario: Preserve an agent-written site

- **WHEN** `output/index.html` already exists when the loop finishes
- **THEN** the harness leaves the agent-authored entry unchanged

#### Scenario: Write the fallback site

- **WHEN** the agent finishes with a final assistant message and `output/index.html` does not exist
- **THEN** the harness writes a minimal HTML fallback containing that message to `output/index.html`

#### Scenario: Write optional response text

- **WHEN** the agent finishes with a final assistant message and `output/response.md` does not exist
- **THEN** the harness may write the message to `output/response.md` as a secondary artifact

#### Scenario: Export the transcript

- **WHEN** the loop finishes and the runtime exposes a session state export
- **THEN** the harness writes it to `output/transcript.json`

### Requirement: Site authoring instructions

The harness SHALL instruct the agent, through the system prompt, to build a self-contained static website at `/workspace/output/index.html` with relative asset paths. The instructions MUST require the agent to use HTML, CSS, and JavaScript for equations, images, and dynamic graphics; to avoid secrets or API keys in the site or response text; to avoid parent-frame or application-storage access; and to load any matching available skill through the `skill` tool before using that skill's tools.

#### Scenario: Prompt requires a site entry

- **WHEN** a run starts
- **THEN** the system prompt requires `output/index.html`
- **AND** requires local assets to use relative paths

#### Scenario: Prompt covers rich output

- **WHEN** the agent plans its response
- **THEN** the prompt directs it to use HTML/CSS/JS for equations, images, and dynamic graphics

#### Scenario: Prompt states the security boundary

- **WHEN** the system prompt is assembled
- **THEN** it forbids secrets and parent-frame or application-storage access
- **AND** identifies the site as sandboxed untrusted content

#### Scenario: Prompt describes optional skills

- **WHEN** one or more skills are available
- **THEN** the system prompt tells the agent to load a matching skill before using it
- **AND** reminds the agent that the generated site still cannot make network requests

### Requirement: Tool and integration surface

The harness SHALL provide the built-in local tools required to read and write the workspace and SHALL load only the skill directories advertised through `AGENT_SKILL_DIRS`. When skills are present, the harness MUST expose the runtime `skill` tool so the agent can read the selected `SKILL.md`. The harness MUST NOT enable MCP servers, web fetch, or toolchain pre-warming in v1.

#### Scenario: Load selected skills

- **WHEN** a run container starts with one or more staged skill directories
- **THEN** the runtime lists those skills in the system prompt
- **AND** the `skill` tool can read each selected skill

#### Scenario: No skills selected

- **WHEN** a run container starts without staged skills
- **THEN** no skill directory is loaded

#### Scenario: No external integrations

- **WHEN** a run container starts
- **THEN** no MCP server is configured
- **AND** web fetch remains disabled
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

The harness SHALL be packaged as a container image tagged `homebase/agent-runtime:0.1.0`. The image MUST be built in multiple stages, MUST install dependencies with the token supplied as a BuildKit secret, MUST run as a non-root user, and MUST NOT contain the token in any layer or environment variable. The image MUST include a pinned Firecrawl CLI (`firecrawl-cli@1.30.0`) for the built-in Firecrawl skill.

#### Scenario: Build with a secret

- **WHEN** the image is built with the token secret supplied
- **THEN** dependency installation succeeds
- **AND** the resulting image contains no token in its layers, history, or environment

#### Scenario: Run unprivileged

- **WHEN** the image runs
- **THEN** the process runs under a non-root user
- **AND** only the mounted workspace and temporary filesystem are writable

#### Scenario: Firecrawl CLI is present

- **WHEN** the built image runs `firecrawl --version`
- **THEN** it reports the pinned Firecrawl CLI version
- **AND** no browser login is required when `FIRECRAWL_API_KEY` is set

#### Scenario: No skill secret in the image

- **WHEN** the image is inspected
- **THEN** no `FIRECRAWL_API_KEY` value is present in layers, history, labels, or environment defaults

### Requirement: Failure reporting and exit codes

The harness SHALL exit with code `0` only when the loop completed and both the site entry and result metadata were written. It MUST exit non-zero for configuration, provider, or runtime failures, and MUST record a human-readable error in `result.json` whenever the output directory is writable. A missing site entry after fallback MUST be treated as a failure.

The harness MUST write `result.json` before shutdown and MUST exit within a bounded time after completing, even when the agent runtime leaves background sockets, timers, or workers open. Closing the runtime context MUST be bounded so a slow shutdown cannot keep the container alive.

#### Scenario: Report a provider failure

- **WHEN** the provider rejects requests or cannot be reached
- **THEN** the harness records the failure in `result.json`
- **AND** exits non-zero

#### Scenario: Missing site entry

- **WHEN** the loop finishes with no `index.html` and no final assistant text to fall back to
- **THEN** the harness records a missing-output failure
- **AND** exits non-zero

#### Scenario: Successful exit

- **WHEN** the loop finishes and the site entry and result metadata are written
- **THEN** the harness exits with code `0`
- **AND** does not wait for unrelated background handles

#### Scenario: Lingering runtime handles

- **WHEN** the loop and result writes finish but the runtime keeps timers or sockets open
- **THEN** closing the runtime context is bounded
- **AND** the process exits with the recorded code within a few seconds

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

