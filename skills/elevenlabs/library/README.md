# Vendored ElevenLabs skills

These files are copied from https://github.com/elevenlabs/skills at commit
`f828f8ee766036225b64c618fac1202337f5b486` (MIT license, see `LICENSE`).

Only the product skills are included; the upstream onboarding, setup-api-key, evaluation,
and maintenance files are not. They are reference material for the `elevenlabs` skill staged
by Agent Homebase. The top-level `SKILL.md` explains the environment: the API key is injected
as `ELEVENLABS_API_KEY`, there is no browser, and packages cannot be installed.

Upstream setup and SDK installation instructions in these files do not apply here; translate
their API details to direct HTTPS calls instead.
