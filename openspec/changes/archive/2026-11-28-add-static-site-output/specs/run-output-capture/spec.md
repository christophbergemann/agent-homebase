## MODIFIED Requirements

### Requirement: Output directory contract

Each run SHALL have a writable `output/` directory inside its workspace, created before the container starts. The runtime harness MUST be instructed to build a static website rooted at `output/index.html`, with relative assets under the same directory, and the backend MUST capture only files under this directory as run artifacts.

#### Scenario: Prepare the output directory

- **WHEN** a run is prepared
- **THEN** the directory `data/runs/<run-id>/workspace/output` exists and is writable by the container user
- **AND** the run input instructs the agent to write a static site rooted at `output/index.html`

#### Scenario: Exclude workspace files outside output

- **WHEN** the run finishes and artifacts are captured
- **THEN** files written elsewhere in the workspace are not exposed as run artifacts

### Requirement: Primary response precedence

After a run completes, the system SHALL expose `output/index.html` as the primary site entry. If the agent did not write that file, the harness MUST write a minimal HTML fallback containing the final assistant message. The system MAY also expose `output/response.md` as a secondary text response when it is present. If neither a site entry nor a final assistant message exists, the run MUST be finalized as `failed` with a missing-output error.

#### Scenario: Agent-authored site wins

- **WHEN** the agent writes `output/index.html` and also produces a final assistant message
- **THEN** the agent-authored site is preserved and exposed as the primary output

#### Scenario: Fall back to a minimal site

- **WHEN** the agent produces a final assistant message but does not write `output/index.html`
- **THEN** the harness writes a minimal HTML fallback containing that message
- **AND** the run can succeed

#### Scenario: Text response is retained

- **WHEN** `output/response.md` exists alongside the site entry
- **THEN** the text response is captured as a secondary artifact
- **AND** the site remains the primary output

#### Scenario: No output produced

- **WHEN** the container exits successfully but no site entry and no final assistant message exist
- **THEN** the run is finalized as `failed` with an error identifying the missing output

### Requirement: Capture limits

The backend SHALL enforce configurable per-file and per-run total size limits during capture. The primary `index.html` entry MUST be captured before other files; if it is missing, unreadable, or exceeds the per-file limit or the run's total budget, the run MUST be finalized as `failed` with a missing or oversized site error. Secondary files over the per-file limit MUST be recorded as skipped, and once the total limit is reached remaining secondary files are skipped. Exceeding a limit for a secondary file MUST NOT by itself change a successful run to failed.

#### Scenario: Capture the entry first

- **WHEN** the output directory contains `index.html` and other large assets
- **THEN** `index.html` is captured before the asset walk
- **AND** the entry is available even if later assets exhaust the total budget

#### Scenario: Oversized entry fails the run

- **WHEN** `index.html` exceeds the per-file limit or cannot fit in the run's total budget
- **THEN** the run is finalized as `failed` with an oversized-site error

#### Scenario: Skip an oversized secondary file

- **WHEN** a secondary asset exceeds the per-file capture limit
- **THEN** the manifest records it as skipped with its size
- **AND** the file is not downloadable or servable

#### Scenario: Stop secondary capture at the total limit

- **WHEN** captured secondary bytes reach the per-run total limit
- **THEN** remaining secondary files are recorded as skipped
- **AND** the run's success status is preserved

### Requirement: Capture timing and integrity

The backend SHALL capture artifacts only after the container has exited. The harness MUST write `index.html` (including any fallback), `response.md` when applicable, and `result.json` atomically by writing a temporary file and renaming it into place, so the backend never captures a partial entry or metadata file.

#### Scenario: Capture after exit

- **WHEN** the container is still running
- **THEN** the backend does not add files from the output directory to the manifest

#### Scenario: Atomic writes

- **WHEN** the harness writes the site entry, text response, or result metadata
- **THEN** the final path appears only after the complete content is written
- **AND** no temporary file remains in the captured manifest
