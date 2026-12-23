## MODIFIED Requirements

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

### Requirement: Failure reporting and exit codes

The harness SHALL exit with code `0` only when the loop completed and both the site entry and result metadata were written. It MUST exit non-zero for configuration, provider, or runtime failures, and MUST record a human-readable error in `result.json` whenever the output directory is writable. A missing site entry after fallback MUST be treated as a failure.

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

## ADDED Requirements

### Requirement: Site authoring instructions

The harness SHALL instruct the agent, through the system prompt, to build a self-contained static website at `/workspace/output/index.html` with relative asset paths. The instructions MUST require the agent to use HTML, CSS, and JavaScript for equations, images, and dynamic graphics; to avoid secrets or API keys; and to avoid parent-frame or application-storage access.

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
