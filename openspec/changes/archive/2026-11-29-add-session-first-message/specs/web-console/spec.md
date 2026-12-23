## MODIFIED Requirements

### Requirement: Shared interaction components

The frontend SHALL build interactive chrome from shared Radix-based components rather than raw control elements, covering tabs, modal dialogs, checkboxes, switches, and single-select toggle groups.

#### Scenario: Turn output tabs

- **WHEN** a session turn has a captured site and a text response
- **THEN** the turn view offers `Built output` and `Agent response` tabs
- **AND** the built output is selected first
- **AND** arrow keys and Home/End move between the tabs

#### Scenario: New session dialog

- **WHEN** the user activates `New session`
- **THEN** a modal dialog collects the first message and the skill selection
- **AND** the title is not requested; it is derived from the first message
- **AND** starting creates the session, queues the first turn, and opens the session
- **AND** `Escape` or `Close` dismisses it and clears the draft
- **AND** a failed first turn keeps the dialog open, shows the error, and links to the created session

#### Scenario: Stored skill key toggle

- **WHEN** a skill has a stored credential
- **THEN** `Use stored key` is a switch whose state reflects `useKey`
- **AND** toggling it updates the stored preference without deleting the credential

#### Scenario: Run status filters

- **WHEN** the run list is shown
- **THEN** the status filters form a single-select toggle group
- **AND** selecting `All` clears the status filter

#### Scenario: Expanded site preview

- **WHEN** the user activates `Expand` on a run site
- **THEN** a full-screen modal preview opens with the sandboxed iframe
- **AND** the preview is limited to the dialog's content area
- **AND** closing it restores the inline preview
