## MODIFIED Requirements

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

The system SHALL mount the turn's session workspace at `/workspace` with read-write access and SHALL provide runtime configuration through environment variables. Per-turn input, state copies, and output MUST live under `/workspace/.homebase/turns/<run-id>/`. The workspace path MUST be an absolute host path created before container start. No other host path may be mounted.

#### Scenario: Mount a session workspace

- **WHEN** a session turn's container is created
- **THEN** the session workspace is mounted at `/workspace`
- **AND** the turn's input, state, and output paths resolve inside `.homebase/turns/<run-id>/`

#### Scenario: Inject provider configuration

- **WHEN** a container is created
- **THEN** it receives the configured OpenAI-compatible base URL, API key, model, and runtime limits as environment variables
- **AND** the API key is not written to the container's command line or labels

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

## ADDED Requirements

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
