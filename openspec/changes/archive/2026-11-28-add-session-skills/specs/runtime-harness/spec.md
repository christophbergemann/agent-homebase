## MODIFIED Requirements

### Requirement: Site authoring instructions

The harness SHALL instruct the agent, through the system prompt, to build a self-contained static website at `/workspace/output/index.html` with relative asset paths. The instructions MUST require the agent to use HTML, CSS, and JavaScript for equations, images, and dynamic graphics; to avoid secrets or API keys in the site or response text; to avoid parent-frame or application-storage access; and to load any matching available skill through the `skill` tool before using that skill's tools.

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

#### Scenario: Prompt describes optional skills

- **WHEN** one or more skills are available
- **THEN** the system prompt tells the agent to load a matching skill before using it
- **AND** reminds the agent that the generated site still cannot make network requests

### Requirement: Tool and integration surface

The harness SHALL provide the built-in local tools required to read and write the workspace and SHALL load only the skill directories advertised through `AGENT_SKILL_DIRS`. When skills are present, the harness MUST expose the runtime `skill` tool so the agent can read the selected `SKILL.md`. The harness MUST NOT enable MCP servers, web fetch, or toolchain pre-warming in v1.

#### Scenario: Load selected skills

- **WHEN** a run container starts with one or more staged skill directories
- **THEN** the runtime lists those skills in the system prompt
- **AND** the `skill` tool can read each selected skill

#### Scenario: No skills selected

- **WHEN** a run container starts without staged skills
- **THEN** no skill directory is loaded

#### Scenario: No external integrations

- **WHEN** a run container starts
- **THEN** no MCP server is configured
- **AND** web fetch remains disabled
- **AND** the pre-warm step is disabled

#### Scenario: Write access to the workspace

- **WHEN** the agent chooses to write its response
- **THEN** the built-in write tool can create files under the mounted workspace

### Requirement: Runtime image build

The harness SHALL be packaged as a container image tagged `homebase/agent-runtime:0.1.0`. The image MUST be built in multiple stages, MUST install dependencies with the token supplied as a BuildKit secret, MUST run as a non-root user, and MUST NOT contain the token in any layer or environment variable. The image MUST include a pinned Firecrawl CLI (`firecrawl-cli@1.30.0`) for the built-in Firecrawl skill.

#### Scenario: Build with a secret

- **WHEN** the image is built with the token secret supplied
- **THEN** dependency installation succeeds
- **AND** the resulting image contains no token in its layers, history, or environment

#### Scenario: Run unprivileged

- **WHEN** the image runs
- **THEN** the process runs under a non-root user
- **AND** only the mounted workspace and temporary filesystem are writable

#### Scenario: Firecrawl CLI is present

- **WHEN** the built image runs `firecrawl --version`
- **THEN** it reports the pinned Firecrawl CLI version
- **AND** no browser login is required when `FIRECRAWL_API_KEY` is set

#### Scenario: No skill secret in the image

- **WHEN** the image is inspected
- **THEN** no `FIRECRAWL_API_KEY` value is present in layers, history, labels, or environment defaults
