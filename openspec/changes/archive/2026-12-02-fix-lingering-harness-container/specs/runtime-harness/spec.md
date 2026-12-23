## MODIFIED Requirements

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
