## MODIFIED Requirements

### Requirement: Session creation and title

The system SHALL allow a user to create a persistent session with an optional title. A session created without a title MUST receive a bounded title summarized from its first turn prompt: its first usable sentence, stripped of conversational lead-ins and leading Markdown markers, and capped at a word boundary without splitting a word. A new session MUST persist an identifier, title, workspace and state references, creation and update timestamps, and MUST start idle.

#### Scenario: Create a session with a title

- **WHEN** the user creates a session with a non-empty title
- **THEN** the system persists the session with that title
- **AND** the session starts idle with no turns

#### Scenario: Summarize a title from the first turn

- **WHEN** the user creates a session without a title and appends its first turn
- **THEN** the session title is summarized from the prompt's first usable sentence
- **AND** leading Markdown markers and conversational lead-ins are dropped
- **AND** the title is capped at a word boundary without breaking words

#### Scenario: Keep short prompts intact

- **WHEN** the first prompt is a single short sentence with no usable sentence break
- **THEN** the title keeps the whole prompt, capitalized and without trailing punctuation

#### Scenario: Session is listable after creation

- **WHEN** a session is created
- **THEN** it appears in the session list with zero turns and its creation time
