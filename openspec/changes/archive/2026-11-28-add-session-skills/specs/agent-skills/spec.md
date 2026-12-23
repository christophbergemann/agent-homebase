## ADDED Requirements

### Requirement: Skill catalog discovery

The system SHALL discover skills from a configurable filesystem catalog directory, using one subdirectory per skill containing a `SKILL.md`. Skill name and description MUST come from the `SKILL.md` frontmatter. A skill MAY include a `skill.json` file declaring required environment secrets. Invalid, unreadable, duplicate, or missing-name entries MUST be skipped and logged. The system MUST expose the valid catalog through `GET /api/skills`.

#### Scenario: Discover a valid skill

- **WHEN** the catalog contains `firecrawl/SKILL.md` with a name and description
- **THEN** `GET /api/skills` lists `firecrawl` with that description
- **AND** reports its declared secret requirements and whether they are configured

#### Scenario: Skip an invalid skill

- **WHEN** a catalog subdirectory has no `SKILL.md`, unreadable content, or no frontmatter name
- **THEN** it is not returned by the skills API
- **AND** the backend logs a warning without failing startup

#### Scenario: Reject an unknown skill selection

- **WHEN** a session creation request names a skill that is not in the catalog
- **THEN** the system rejects the request with a validation error
- **AND** no session is created

### Requirement: Session skill selection

The system SHALL allow an optional list of skill names when creating a session. The backend MUST trim and de-duplicate names, preserve the requested order, validate every name against the catalog, and persist the selection with the session. Session responses MUST return the selected skill names. The selection MUST NOT change after the session is created.

#### Scenario: Create a session with skills

- **WHEN** the user creates a session with `["firecrawl"]`
- **THEN** the session is persisted with `firecrawl` selected
- **AND** session list and detail responses include `firecrawl`

#### Scenario: Create a session without skills

- **WHEN** the user creates a session without a skill list
- **THEN** the session is persisted with an empty skill selection
- **AND** turns run without any skill directory

#### Scenario: Skill selection is immutable

- **WHEN** a session has already been created
- **THEN** there is no endpoint or UI action that changes its skill selection

### Requirement: Encrypted skill secrets

The system SHALL persist skill secrets encrypted with the existing AES-256-GCM secret store. Secrets MUST be keyed by skill name and environment variable name. The API MUST return only whether a secret is configured and a masked hint; it MUST NOT return plaintext values. A blank value in an update MUST preserve the existing secret, and a non-blank value MUST replace it.

#### Scenario: Save a Firecrawl API key

- **WHEN** the user submits a non-empty `FIRECRAWL_API_KEY`
- **THEN** the backend encrypts and stores it
- **AND** `GET /api/skills` reports the Firecrawl secret as configured with a masked hint

#### Scenario: Preserve an existing secret

- **WHEN** the user submits an empty value for an already configured secret
- **THEN** the stored secret is unchanged

#### Scenario: Never return plaintext

- **WHEN** any skill or settings response is serialized
- **THEN** it contains no plaintext secret value
- **AND** no secret is written to logs, labels, or skill files

### Requirement: Skill staging and admission

Before a turn container is created, the system SHALL stage every selected skill directory into the session workspace at `.homebase/skills/<name>/` and set `AGENT_SKILL_DIRS` to that directory when at least one skill is selected. Staging MUST refresh from the catalog. The system MUST resolve every declared secret into container environment variables. If a required secret is missing, the turn MUST fail before container creation with an error naming the skill and where to configure it.

#### Scenario: Stage selected skills

- **WHEN** a session with `firecrawl` starts a turn
- **THEN** `.homebase/skills/firecrawl/SKILL.md` exists in the session workspace
- **AND** the container receives `AGENT_SKILL_DIRS=/workspace/.homebase/skills`
- **AND** the runtime prompt lists only the selected skills

#### Scenario: No skills selected

- **WHEN** a session with no skills starts a turn
- **THEN** no skill directory is advertised to the runtime
- **AND** `AGENT_SKILL_DIRS` is empty

#### Scenario: Missing required secret

- **WHEN** a session selects a skill whose required secret is not configured
- **THEN** the turn is finalized as `failed` before a container is created
- **AND** the error names the skill and the Settings page

#### Scenario: Skill files stay out of captured output

- **WHEN** the site and artifacts are served
- **THEN** staged skill files under `.homebase/skills/` are not part of the captured output

### Requirement: Firecrawl skill

The system SHALL ship a built-in `firecrawl` skill and a runtime image containing the pinned Firecrawl CLI. The skill MUST instruct the agent to use the preinstalled CLI with `FIRECRAWL_API_KEY`, to store evidence under `/workspace/.firecrawl`, to embed retrieved data in the final self-contained site, and never to run interactive login, initialization, or print the API key.

#### Scenario: Load the Firecrawl skill

- **WHEN** the agent loads the `firecrawl` skill
- **THEN** it receives instructions for search, scrape, parse, and troubleshooting commands
- **AND** is told the CLI is already installed and authenticated by environment

#### Scenario: Run a Firecrawl search

- **WHEN** the agent runs a documented Firecrawl command in a turn container
- **THEN** the CLI uses the injected key and writes results under the workspace
- **AND** no browser login is required

#### Scenario: Missing CLI in the image

- **WHEN** the runtime image does not contain the Firecrawl CLI
- **THEN** the skill verification fails and the image must be rebuilt before use
