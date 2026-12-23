## 1. Skill catalog

- [x] 1.1 Add `skills/elevenlabs/SKILL.md` with frontmatter and REST API guidance.
- [x] 1.2 Declare `ELEVENLABS_API_KEY` as required in `skill.json`.
- [x] 1.3 Vendor the upstream ElevenLabs product skills and MIT license under `library/`.
- [x] 1.4 Cover speech, sound effects, music, transcription, agents, and media embedding.
- [x] 1.5 Tell the agent not to install packages, sign in through a browser, or expose the key.

## 2. Console behavior

- [x] 2.1 Hide the keyless toggle when every secret is required.
- [x] 2.2 Show a clear warning if a required key is stored but disabled.
- [x] 2.3 Block starting a session that selects an unconfigured skill and link to Settings.
- [x] 2.4 Add frontend tests for both behaviors.

## 3. Verification and docs

- [x] 3.1 Confirm the catalog lists ElevenLabs with a required secret and saving marks it configured.
- [x] 3.2 Confirm the New Session dialog blocks selection before the key is saved.
- [x] 3.3 Update README and `docs/setup.md` with the key requirement and troubleshooting.
- [x] 3.4 Run frontend lint/tests/build and restart the backend with the new catalog.
