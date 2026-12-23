## 1. Skill catalog and data model

- [x] 1.1 Create `skills/firecrawl/SKILL.md` with the container-specific Firecrawl CLI workflow and `skills/firecrawl/skill.json` declaring `FIRECRAWL_API_KEY`.
- [x] 1.2 Add `HOMEBASE_SKILLS_DIR` configuration defaulting to `<repo>/skills`.
- [x] 1.3 Add migration `0004_skills.sql` with `sessions.skills TEXT NOT NULL DEFAULT '[]'` and the `skill_secrets` table.
- [x] 1.4 Extend session models/DTOs with selected skills and add skill catalog/secret DTOs.
- [x] 1.5 Add repository operations for session skills and encrypted skill-secret get/upsert.
- [x] 1.6 Add repository tests for session skill persistence and skill secret round-trips.

## 2. Skill service and API

- [x] 2.1 Implement skill catalog scanning with `SKILL.md` frontmatter parsing, `skill.json` metadata, duplicate/invalid handling, and cached definitions.
- [x] 2.2 Implement skill selection validation: trim, de-duplicate, reject unknown names, and preserve order.
- [x] 2.3 Implement encrypted secret upsert/list behavior using `SecretBox`, including masked hints and blank-value preservation.
- [x] 2.4 Implement skill workspace staging: copy selected skill directories to `.homebase/skills/<name>/` and guard against path traversal.
- [x] 2.5 Implement required-secret resolution into environment variables and an actionable error for missing required secrets.
- [x] 2.6 Add `GET /api/skills` and `PUT /api/skills/{name}/secrets`.
- [x] 2.7 Add route/service tests for catalog discovery, validation, secret masking, blank preservation, and unknown skills.

## 3. Session integration

- [x] 3.1 Add optional `skills` to session creation input and validate it through the skill service before persisting.
- [x] 3.2 Return selected skills from session create/list/detail responses.
- [x] 3.3 Update session-creation tests for with-skill, without-skill, duplicate, and unknown-skill cases.
- [x] 3.4 Show selected skill badges on session detail and expose skills in the frontend session types.

## 4. Container and orchestrator integration

- [x] 4.1 Resolve the session's skills and secret environment before container creation; fail the run before creating a container when a required secret is missing.
- [x] 4.2 Stage selected skills before preparing the turn input and set `AGENT_SKILL_DIRS` only when skills are selected.
- [x] 4.3 Pass configured skill secrets into the container environment without labels, command lines, or log output.
- [x] 4.4 Add unit/integration tests for staged skill files, env injection, empty skill sets, and missing-secret failure.
- [x] 4.5 Verify staged skill files stay outside the captured output/site paths.

## 5. Runtime and Firecrawl

- [x] 5.1 Update the system prompt to describe optional skills and the `skill` tool instead of claiming no skills exist.
- [x] 5.2 Install pinned `firecrawl-cli@1.30.0` in the runtime image.
- [x] 5.3 Verify `firecrawl --version` and `firecrawl --status` behavior in the image with a test key or dry check.
- [x] 5.4 Confirm the Firecrawl skill file avoids interactive login/init and keeps CLI caches under the workspace or `/tmp`.
- [x] 5.5 Add runtime tests for prompt skill wording and input/output compatibility.

## 6. Frontend

- [x] 6.1 Add skill types, API client methods, and hooks for listing skills and saving skill secrets.
- [x] 6.2 Replace one-click session creation with a form containing optional title and skill toggles, including configuration status.
- [x] 6.3 Add a Settings section for Firecrawl API key entry with masked/configured feedback and no plaintext echo.
- [x] 6.4 Show selected skills on session detail and list views.
- [x] 6.5 Add frontend tests for session skill toggles, settings secret save, skill badges, and empty states.

## 7. Verification and documentation

- [x] 7.1 Update `docs/setup.md` and `README.md` with skills, Firecrawl setup, `HOMEBASE_SKILLS_DIR`, API-key configuration, and image rebuild requirements.
- [x] 7.2 Document that the linked setup is Firecrawl (not Firebase) and that the catalog is generic for future skills.
- [x] 7.3 Run backend `cargo fmt --check`, clippy, and the full test suite.
- [x] 7.4 Run frontend lint, tests, typecheck, and production build.
- [x] 7.5 Run runtime typecheck and tests.
- [x] 7.6 Run `openspec validate add-session-skills --strict`.
- [x] 7.7 Rebuild the runtime image with the GitHub Packages token and verify the Firecrawl CLI is present.
