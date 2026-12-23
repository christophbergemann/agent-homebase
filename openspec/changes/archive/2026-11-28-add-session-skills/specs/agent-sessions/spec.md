## ADDED Requirements

### Requirement: Session skill selection

The system SHALL accept an optional list of skill names when creating a session, validate every name against the skill catalog, de-duplicate the list, and persist it with the session. Session creation, list, and detail responses MUST include the selected skill names. The selection MUST be fixed at creation time and MUST default to no skills when omitted.

#### Scenario: Create a session with selected skills

- **WHEN** the user creates a session with `skills: ["firecrawl"]`
- **THEN** the session is persisted with `firecrawl` selected
- **AND** the response includes `skills: ["firecrawl"]`

#### Scenario: Create a session without skills

- **WHEN** the user creates a session without a skill list
- **THEN** the session is persisted with an empty skill list
- **AND** its turns have no selected skills

#### Scenario: Reject an unknown skill

- **WHEN** the user creates a session naming a skill that is not in the catalog
- **THEN** the system rejects the request with a validation error
- **AND** no session is created

#### Scenario: Skills are fixed at creation

- **WHEN** a session already exists
- **THEN** its skill selection cannot be changed through the session API or UI

## MODIFIED Requirements

### Requirement: Session listing and inspection

The system SHALL list sessions with their title, turn count, last activity, selected skills, and whether a turn is executing or waiting. Session detail MUST return metadata plus turns ordered by turn index, identify the latest turn, identify any queued turn with its 1-based queue position, and include the selected skills. Unknown sessions MUST return not-found.

#### Scenario: List sessions

- **WHEN** the user requests the session list
- **THEN** sessions are returned with title, turn count, last activity, selected skills, and active or waiting indicator
- **AND** the most recently active sessions appear first

#### Scenario: Inspect a session

- **WHEN** the user requests an existing session
- **THEN** the response includes the session metadata, selected skills, and its turns in turn-index order
- **AND** identifies the latest turn
- **AND** reports the queue position when the latest turn is waiting

#### Scenario: Unknown session

- **WHEN** the user requests a session that does not exist
- **THEN** the system returns not-found
