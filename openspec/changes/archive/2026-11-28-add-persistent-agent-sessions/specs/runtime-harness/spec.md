## MODIFIED Requirements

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

## ADDED Requirements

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
