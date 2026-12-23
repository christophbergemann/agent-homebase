## ADDED Requirements

### Requirement: Follow-up site seeding

When a follow-up turn is prepared and a previous successful turn in the same session has a captured site, the backend SHALL copy that site's files into the new turn's output directory before the container starts. Harness files (`result.json`, `response.md`, `transcript.json`, and `trace.json`) MUST NOT be copied. The runtime prompt MUST tell the agent that the directory already contains the current site and to update it in place while keeping its assets.

#### Scenario: Seed a follow-up turn

- **WHEN** the second turn of a session is prepared after a successful turn produced a site
- **THEN** the new output directory contains the previous `index.html` and its assets
- **AND** the previous harness files are not copied

#### Scenario: Skip failed or empty predecessors

- **WHEN** the previous turns failed or produced no site
- **THEN** the new output directory starts empty apart from what the turn creates

#### Scenario: Text-only follow-up keeps the site

- **WHEN** a follow-up agent returns only text without rewriting `index.html`
- **THEN** the seeded site remains the turn's primary output
- **AND** the working application is not replaced by the fallback page
