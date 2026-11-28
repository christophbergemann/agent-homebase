# Run Output Capture Specification

## Purpose
Define the output directory contract, capture agent responses and artifacts, and serve them safely with size limits.

## Requirements
### Requirement: Output directory contract

Each run SHALL have a writable `output/` directory inside its workspace, created before the container starts. The runtime harness MUST be instructed to write its primary response to `output/response.md`, and the backend MUST capture only files under this directory as run artifacts.

#### Scenario: Prepare the output directory

- **WHEN** a run is prepared
- **THEN** the directory `data/runs/<run-id>/workspace/output` exists and is writable by the container user
- **AND** the run input instructs the agent to write its response to `output/response.md`

#### Scenario: Exclude workspace files outside output

- **WHEN** the run finishes and artifacts are captured
- **THEN** files written elsewhere in the workspace are not exposed as run artifacts

### Requirement: Primary response precedence

After a run completes, the system SHALL expose `output/response.md` as the primary response. If the agent did not write that file, the harness MUST write the final assistant message to it. If neither the agent nor the harness produced a response, the run MUST be finalized as `failed` with a missing-output error.

#### Scenario: Agent-authored response wins

- **WHEN** the agent writes `output/response.md` and also produces a final assistant message
- **THEN** the agent-authored file is preserved and exposed as the primary response

#### Scenario: Fall back to the final message

- **WHEN** the agent produces a final assistant message but does not write `output/response.md`
- **THEN** the harness writes that message to `output/response.md`
- **AND** the run can succeed

#### Scenario: No response produced

- **WHEN** the container exits successfully but no response file and no final assistant message exist
- **THEN** the run is finalized as `failed` with an error identifying the missing output

### Requirement: Result metadata

The harness SHALL write `output/result.json` for every run attempt, including successful and failed attempts. The file MUST contain a schema version, run identifier, status, effective model, start and finish timestamps, and an error description when applicable.

#### Scenario: Successful result

- **WHEN** the harness completes a run successfully
- **THEN** `output/result.json` records status `succeeded` and the effective model
- **AND** the backend reads the recorded status and timings

#### Scenario: Failed result

- **WHEN** the harness cannot complete the run
- **THEN** `output/result.json` records status `failed` and an error description
- **AND** the container exits with a non-zero code

### Requirement: Artifact manifest

After the container exits, the backend SHALL scan the output directory recursively and persist a manifest of regular files containing each relative path, size in bytes, and SHA-256 digest. Symbolic links that resolve outside the output directory MUST be excluded.

#### Scenario: Record captured files

- **WHEN** the output directory contains regular files
- **THEN** each file appears in the manifest with its relative path, size, and digest
- **AND** the manifest is returned with the run detail

#### Scenario: Exclude escaping symlinks

- **WHEN** a symbolic link in the output directory resolves outside that directory
- **THEN** the link is not followed and is excluded from the manifest

### Requirement: Artifact retrieval

The system SHALL serve captured artifacts by their manifest path. Retrieval MUST reject path traversal, MUST NOT serve files outside the output directory, and MUST return the stored bytes unchanged with an appropriate content type.

#### Scenario: Download a captured file

- **WHEN** the user requests a path present in the manifest
- **THEN** the system returns that file's bytes
- **AND** the response includes the file's content type derived from its extension

#### Scenario: Reject traversal

- **WHEN** a request path contains `..`, an absolute path, or resolves outside the output directory
- **THEN** the system rejects the request
- **AND** no file contents are returned

#### Scenario: Unknown artifact

- **WHEN** the user requests a path that is not in the manifest
- **THEN** the system returns not-found

### Requirement: Capture limits

The backend SHALL enforce configurable per-file and per-run total size limits during capture. Files over the per-file limit MUST be recorded as skipped with their reported size, and once the total limit is reached no further files are captured. Exceeding a limit MUST NOT by itself change a successful run to failed.

#### Scenario: Skip an oversized file

- **WHEN** a file exceeds the per-file capture limit
- **THEN** the manifest records it as skipped with its size
- **AND** the file is not downloadable

#### Scenario: Stop at the total limit

- **WHEN** captured bytes reach the per-run total limit
- **THEN** remaining files are recorded as skipped
- **AND** the run's success status is preserved

### Requirement: Capture timing and integrity

The backend SHALL capture artifacts only after the container has exited. The harness MUST write `response.md` and `result.json` atomically by writing a temporary file and renaming it into place, so the backend never captures a partial file.

#### Scenario: Capture after exit

- **WHEN** the container is still running
- **THEN** the backend does not add files from the output directory to the manifest

#### Scenario: Atomic writes

- **WHEN** the harness writes a result file
- **THEN** the final path appears only after the complete content is written
- **AND** no temporary file remains in the captured manifest
