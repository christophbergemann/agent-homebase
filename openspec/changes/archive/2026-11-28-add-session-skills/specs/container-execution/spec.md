## MODIFIED Requirements

### Requirement: Execution environment and mounts

The system SHALL mount the turn's session workspace at `/workspace` with read-write access and SHALL provide runtime configuration through environment variables. Per-turn input, state copies, and output MUST live under `/workspace/.homebase/turns/<run-id>/`. Selected skills MUST be staged under `/workspace/.homebase/skills/` and advertised through `AGENT_SKILL_DIRS`; no skills means an empty skill directory list. The workspace path MUST be an absolute host path created before container start. No other host path may be mounted.

#### Scenario: Mount a session workspace

- **WHEN** a session turn's container is created
- **THEN** the session workspace is mounted at `/workspace`
- **AND** the turn's input, state, and output paths resolve inside `.homebase/turns/<run-id>/`

#### Scenario: Stage selected skills

- **WHEN** a session with selected skills starts a turn
- **THEN** those skill directories are staged under `.homebase/skills/` in the session workspace
- **AND** the container receives `AGENT_SKILL_DIRS=/workspace/.homebase/skills`

#### Scenario: Inject provider configuration

- **WHEN** a container is created
- **THEN** it receives the configured OpenAI-compatible base URL, API key, model, and runtime limits as environment variables
- **AND** the API key is not written to the container's command line or labels

#### Scenario: Inject skill secrets

- **WHEN** a selected skill declares a configured secret environment variable
- **THEN** the container receives that variable in its environment
- **AND** the value is not written to labels, command lines, skill files, or logs
