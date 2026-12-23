## MODIFIED Requirements

### Requirement: One container per run

The system SHALL execute each turn in its own Docker container. Containers MUST NOT be reused across turns or sessions, and a session MUST NOT keep a container alive between turns. Containers MUST be labeled with `homebase.managed=true` and the owning run identifier.

#### Scenario: Create a dedicated container for a turn

- **WHEN** a turn is scheduled
- **THEN** the backend creates a container from the configured runtime image
- **AND** the container carries the managed label and the run identifier label

#### Scenario: Do not reuse a container

- **WHEN** a new turn is scheduled after a previous turn finished
- **THEN** a new container is created rather than restarting or reusing the previous one

#### Scenario: No long-lived session container

- **WHEN** a session is between turns
- **THEN** no container for that session remains running

### Requirement: Execution environment and mounts

The system SHALL mount the turn's workspace at `/workspace` with read-write access and SHALL provide runtime configuration through environment variables. A standalone run mounts its run workspace; a session turn mounts the session's persistent workspace. Per-turn input, state copies, and output MUST live under `/workspace/.homebase/turns/<run-id>/`. The workspace path MUST be an absolute host path created before container start. No other host path may be mounted.

#### Scenario: Mount a session workspace

- **WHEN** a session turn's container is created
- **THEN** the session workspace is mounted at `/workspace`
- **AND** the turn's input, state, and output paths resolve inside `.homebase/turns/<run-id>/`

#### Scenario: Mount a standalone run workspace

- **WHEN** a standalone run's container is created
- **THEN** that run's workspace is mounted at `/workspace`

#### Scenario: Inject provider configuration

- **WHEN** a container is created
- **THEN** it receives the configured OpenAI-compatible base URL, API key, model, and runtime limits as environment variables
- **AND** the API key is not written to the container's command line or labels

### Requirement: Container cleanup

The backend SHALL remove containers for terminal runs, except where retention is explicitly configured, and MUST remove managed containers whose run no longer exists. Container removal MUST NOT delete captured turn files, the session workspace, or the session state.

#### Scenario: Remove a finished container

- **WHEN** a run or session turn reaches a terminal status
- **THEN** its container is stopped if necessary and removed according to the retention setting
- **AND** the per-turn output remains captured
- **AND** the session workspace and state remain available

#### Scenario: Remove an orphaned container

- **WHEN** the backend finds a managed container whose run identifier has no persisted run
- **THEN** the container is removed
- **AND** the action is logged
