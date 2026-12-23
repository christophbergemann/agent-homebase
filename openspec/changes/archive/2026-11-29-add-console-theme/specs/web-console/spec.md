## ADDED Requirements

### Requirement: Shared interaction components

The frontend SHALL build interactive chrome from shared Radix-based components rather than raw control elements, covering tabs, modal dialogs, checkboxes, switches, and single-select toggle groups.

#### Scenario: Turn output tabs

- **WHEN** a session turn has a captured site and a text response
- **THEN** the turn view offers `Built output` and `Agent response` tabs
- **AND** the built output is selected first
- **AND** arrow keys and Home/End move between the tabs

#### Scenario: New session dialog

- **WHEN** the user activates `New session`
- **THEN** a modal dialog collects the optional title and skill selection
- **AND** `Escape` or `Close` dismisses it and clears the draft
- **AND** a failed creation keeps the dialog open and shows the error inside it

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

### Requirement: Console theme

The frontend SHALL use a dark black-and-green palette across every page, with a restrained terminal influence.

#### Scenario: Consistent surfaces and accents

- **WHEN** any page renders
- **THEN** surfaces use near-black greens, borders use muted green, and primary actions, focus rings, and active states use green
- **AND** no page retains the previous blue, purple, or sky accents

#### Scenario: Subtle backdrop

- **WHEN** the app shell loads
- **THEN** the page background shows a faint green grid and glow
- **AND** text selection and scrollbars use the same green family

#### Scenario: Readable muted text and fields

- **WHEN** a page shows labels, helper text, metadata, or an editable field
- **THEN** muted text stays clearly readable against its surface
- **AND** text inputs, textareas, and selects use a surface lighter than the surrounding card with a visible border
- **AND** placeholders remain legible while staying dimmer than entered values

#### Scenario: Readable status colors

- **WHEN** a run status is rendered
- **THEN** queued and cancelled states use muted neutrals, active states use green, cancelling uses amber, failed uses rose, and succeeded uses emerald
