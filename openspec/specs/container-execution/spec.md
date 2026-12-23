# Container Execution Specification

## Purpose
Execute each run in an isolated, hardened Docker container with defined mounts, limits, logs, timeouts, and cleanup.
## Requirements
### Requirement: One container per run

The system SHALL execute each session turn in its own Docker container. Containers MUST NOT be reused across turns or sessions, and a session MUST NOT keep a container alive between turns. A container MUST be created only after the scheduler grants the run a slot. Containers MUST be labeled with `homebase.managed=true` and the owning run identifier.

#### Scenario: Create a dedicated container for a turn

- **WHEN** the scheduler starts a queued turn
- **THEN** the backend creates a container from the configured runtime image
- **AND** the container carries the managed label and the run identifier label

#### Scenario: Do not reuse a container

- **WHEN** a new turn is scheduled after a previous turn finished
- **THEN** a new container is created rather than restarting or reusing the previous one

#### Scenario: No long-lived session container

- **WHEN** a session is between turns
- **THEN** no container for that session remains running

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

### Requirement: Isolation and security constraints

Containers SHALL run as a non-root user with `no-new-privileges` enabled, MUST NOT publish ports, MUST NOT use host networking, and MUST NOT be privileged. The root filesystem MUST be read-only except for the workspace mount and a writable temporary filesystem at `/tmp`.

#### Scenario: Start a hardened container

- **WHEN** the backend creates a run container
- **THEN** the container configuration uses a non-root user, no published ports, no host network, no privileged mode, and a read-only root filesystem
- **AND** `/tmp` is mounted as a writable temporary filesystem

#### Scenario: Reject unsafe overrides

- **WHEN** a container configuration would grant privileged mode, host networking, or a Docker socket mount
- **THEN** the backend refuses to create the container
- **AND** the run fails with a configuration error

### Requirement: Resource limits

Every run container SHALL be created with bounded memory, CPU, and process limits derived from configuration. A container MUST NOT be able to consume unbounded host memory or process identifiers.

#### Scenario: Apply limits

- **WHEN** a container is created
- **THEN** memory, CPU, and PID limits from configuration are applied
- **AND** the effective limits are recorded in the run event history

### Requirement: Image preflight

Before creating a container, the backend SHALL verify that the configured runtime image exists locally. If it does not, the run MUST fail with an actionable error, its scheduler slot MUST be released, and no container may be created.

#### Scenario: Missing runtime image

- **WHEN** a run is scheduled and the runtime image is not present
- **THEN** the run is finalized as `failed` with an error naming the missing image and the build command
- **AND** no container is created
- **AND** the scheduler slot is released

#### Scenario: Image present

- **WHEN** the configured image exists locally
- **THEN** the backend proceeds to container creation

### Requirement: Exit handling

The backend SHALL wait for the container to exit and MUST record the exit code. Exit code `0` maps to `succeeded`; any non-zero exit maps to `failed` unless the run is being cancelled, in which case it maps to `cancelled`.

#### Scenario: Successful exit

- **WHEN** the container exits with code `0`
- **THEN** the run is finalized as `succeeded`
- **AND** the exit code is persisted

#### Scenario: Failed exit

- **WHEN** the container exits with a non-zero code and cancellation was not requested
- **THEN** the run is finalized as `failed`
- **AND** the exit code and a log-derived error summary are persisted

### Requirement: Log capture

The backend SHALL stream the container's standard output and standard error into the run's log file while it runs. It MUST expose the captured log through the run API and MUST mark the log as truncated when the configured size limit is reached.

#### Scenario: Capture logs

- **WHEN** a running container writes to stdout or stderr
- **THEN** the backend appends the output to the run's log file
- **AND** the log remains available after the container is removed

#### Scenario: Bound log growth

- **WHEN** captured log output exceeds the configured limit
- **THEN** the backend stops appending and records that the log was truncated

### Requirement: Wall-clock timeout

The backend SHALL enforce a configurable wall-clock limit per run. When the limit is exceeded it MUST stop and then kill the container, capture any available output, and finalize the run as `failed` with a timeout error.

#### Scenario: Kill a timed-out run

- **WHEN** a run exceeds its wall-clock limit
- **THEN** the backend stops the container and kills it after the grace period
- **AND** the run is finalized as `failed` with a timeout error
- **AND** any output already written remains captured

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

### Requirement: Parallel slot admission

The system SHALL gate every container start on a scheduler slot. It MUST NOT create a container for a queued run until the scheduler has reserved a slot, and it MUST release that slot when the task exits without starting a container or when the run reaches a terminal status. Creating a container MUST fail cleanly, leaving the run failed and the slot released, if the slot is no longer valid.

#### Scenario: Start only with a reserved slot

- **WHEN** the scheduler selects a queued run
- **THEN** it reserves one slot before spawning the execution task
- **AND** the task starts the container only after claiming the run

#### Scenario: Release a slot on early exit

- **WHEN** a selected task exits before creating a container because the run was cancelled, already claimed, or missing
- **THEN** the reservation is released immediately
- **AND** another queued run may use the slot

#### Scenario: Do not exceed the limit

- **WHEN** the number of reserved or executing slots equals `max_parallelism`
- **THEN** no additional container is created
- **AND** queued runs remain waiting

