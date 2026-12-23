## ADDED Requirements

### Requirement: Result-based completion for lingering containers

While a run container is active, the backend SHALL poll for `output/result.json`. When the harness result appears, the backend MUST allow a short grace period, stop the lingering container, capture the output, and finalize the run from the harness result: `succeeded` when the result says succeeded and the site entry exists, `failed` with the harness error when it says failed, and `cancelled` when it says cancelled. It MUST append a status event noting that the container was stopped after its result. The wall-clock timeout remains the fallback when no result appears.

#### Scenario: Harness finishes but the container lingers

- **WHEN** `output/result.json` reports success while the container is still running
- **THEN** the backend stops the container within a few seconds
- **AND** captures the artifacts and finalizes the run as `succeeded`
- **AND** records the harness finish rather than the wall-clock timeout

#### Scenario: Harness reports failure before exit

- **WHEN** `output/result.json` reports failure while the container is still running
- **THEN** the backend stops the container
- **AND** finalizes the run as `failed` with the harness error

#### Scenario: No result is written

- **WHEN** the container produces no `result.json` before the wall-clock limit
- **THEN** the backend stops the container and fails the run with the wall-clock error
- **AND** captures any partial artifacts for diagnosis
