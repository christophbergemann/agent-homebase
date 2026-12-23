## Why

Sessions can currently research and build sites but cannot produce voice or audio, and agents have no ElevenLabs guidance. Adding ElevenLabs as a built-in skill gives agents speech synthesis, sound effects, music, transcription, and conversational-agent APIs through a single required credential.

## What Changes

- Add a built-in `elevenlabs` skill with `ELEVENLABS_API_KEY` declared as a required secret.
- Vendor the upstream ElevenLabs product skills (MIT) under `skills/elevenlabs/library/` as reference material, including text-to-speech, agents, sound effects, speech-to-text, music, voice conversion, isolation, dubbing, realtime, and speech engine.
- Write the top-level skill for this sandbox: call the REST API with `curl` and the injected key, keep media under `/workspace/.elevenlabs/`, embed local copies in the site, and never install packages, open browsers, or print the key.
- Hide the **Use stored key** keyless toggle for skills whose secrets are all required, so ElevenLabs cannot be switched into a non-working keyless mode.
- Block starting a new session in the console when a selected skill requires a credential that is not configured, with a link to Settings.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `agent-skills`: Adds the ElevenLabs skill and its required-key handling.

## Impact

- **Catalog**: new `skills/elevenlabs/` entry with `SKILL.md`, `skill.json`, and vendored `library/` references.
- **Settings**: required-only skills show the key form without the keyless toggle; saving the key re-enables a disabled secret.
- **Sessions**: the New Session dialog validates selected skills and points at Settings instead of creating a session whose first turn cannot run.
- **Runtime**: no image change; `curl` and `node` are already in the image, and the API key is injected as an environment variable.
- **Docs/specs**: README and `docs/setup.md` describe the key requirement and the lack of CLI/browser setup.
