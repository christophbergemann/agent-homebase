## ADDED Requirements

### Requirement: ElevenLabs skill

The system SHALL ship a built-in `elevenlabs` skill whose `skill.json` declares `ELEVENLABS_API_KEY` as a required secret. The skill MUST instruct the agent to call the ElevenLabs REST API at `https://api.elevenlabs.io/v1` with the injected key, keep generated media and transcripts under `/workspace/.elevenlabs/`, copy media used by the site into the output directory with relative references, and never install packages, start browser sign-in, or print the key. The upstream ElevenLabs product skills MUST be vendored under `skills/elevenlabs/library/` with their license for API reference.

#### Scenario: Catalog requires the key

- **WHEN** the skill catalog is loaded
- **THEN** `GET /api/skills` lists `elevenlabs` with a required `ELEVENLABS_API_KEY` secret
- **AND** marks it unconfigured until the key is saved

#### Scenario: Save the required key

- **WHEN** the user saves `ELEVENLABS_API_KEY` under Settings
- **THEN** the key is encrypted and stored
- **AND** the skill reports configured with a masked hint and no plaintext

#### Scenario: No keyless mode for required-only skills

- **WHEN** every secret of a skill is required
- **THEN** Settings does not offer the **Use stored key** keyless toggle
- **AND** a disabled stored key shows instructions to save it again

#### Scenario: Block starting without the key

- **WHEN** the user selects `elevenlabs` in the New Session dialog before saving its key
- **THEN** starting is blocked with a message linking to Settings
- **AND** no session is created

#### Scenario: Agent uses the API

- **WHEN** a turn runs in a session that selected `elevenlabs`
- **THEN** the container receives `ELEVENLABS_API_KEY` and the staged skill
- **AND** the agent can generate speech or other audio and embed a local copy in the site

#### Scenario: Missing key still fails safely

- **WHEN** a turn is queued for a session that selected `elevenlabs` while the key is missing or disabled
- **THEN** the turn fails before a container is created with an error naming the skill and Settings
