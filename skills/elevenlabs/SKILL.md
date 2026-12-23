---
name: elevenlabs
description: Generate speech, sound effects, music, and transcripts, and build conversational voice agents with the ElevenLabs API.
---

# ElevenLabs

ElevenLabs is available through its REST API with the account key already provided as
`ELEVENLABS_API_KEY`. Never print, log, copy, or embed the key. Do not run interactive
setup (`elevenlabs auth login`, `npx skills add`, `npm install`, SDK installs, or browser
sign-in): this container has no browser, the root filesystem is read-only, and the key is
already configured.

- Base URL: `https://api.elevenlabs.io/v1`
- Auth header: `xi-api-key: $ELEVENLABS_API_KEY`
- Use `curl` (installed) or `node` for JSON handling. Do not install packages.
- Keep generated media under `/workspace/.elevenlabs/`.
- Copy media you want in the site into the output directory and reference it with a relative
  path (`<audio controls src="voice.mp3">`). The sandboxed site cannot fetch from the network,
  so never hotlink ElevenLabs URLs.

## Pick a voice

List the voices the account can use:

```bash
curl -sS --fail "https://api.elevenlabs.io/v1/voices" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -o .elevenlabs/voices.json
```

Use a `voice_id` from that response. George (`JBFqnCBsd6RMkjVDRZzb`) is a safe default on
free plans; voice-library voices can fail with `402 paid_plan_required`. Do not invent IDs.

## Text to speech

```bash
mkdir -p .elevenlabs
node -e 'const {text,model}=JSON.parse(process.argv[1]);process.stdout.write(JSON.stringify({text,model_id:model}))' \
  '{"text":"Welcome to the briefing.","model":"eleven_v4"}' > .elevenlabs/tts.json

curl -sS --fail-with-body "https://api.elevenlabs.io/v1/text-to-speech/JBFqnCBsd6RMkjVDRZzb?output_format=mp3_44100_128" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -H "content-type: application/json" \
  --data-binary @.elevenlabs/tts.json \
  -o .elevenlabs/voice.mp3
```

For longer scripts, write the text to a file and build the JSON with `node`:

```bash
node -e 'const fs=require("fs");process.stdout.write(JSON.stringify({text:fs.readFileSync(".elevenlabs/script.txt","utf8"),model_id:"eleven_v4"}))' > .elevenlabs/tts.json
```

Default model is `eleven_v4`; `eleven_multilingual_v2` is steadier for long-form audio.
Supported output formats include `mp3_44100_128`, `mp3_44100_64`, and `wav_44100`.

## Sound effects

```bash
curl -sS --fail-with-body "https://api.elevenlabs.io/v1/sound-generation" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -H "content-type: application/json" \
  -d '{"text":"short sci-fi interface confirmations","duration_seconds":2.5}' \
  -o .elevenlabs/sfx.mp3
```

## Speech to text

```bash
curl -sS --fail-with-body "https://api.elevenlabs.io/v1/speech-to-text" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -F "file=@.elevenlabs/recording.mp3" \
  -F "model_id=scribe_v1" \
  -o .elevenlabs/transcript.json
```

The response contains `text` plus word-level timings. Do not send media the user did not
provide or create.

## Music

```bash
curl -sS --fail-with-body "https://api.elevenlabs.io/v1/music" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -H "content-type: application/json" \
  -d '{"prompt":"calm ambient bed for a product launch video","music_length_ms":10000}' \
  -o .elevenlabs/music.mp3
```

## Conversational agents

List existing agents:

```bash
curl -sS --fail "https://api.elevenlabs.io/v1/convai/agents" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -o .elevenlabs/agents.json
```

Create an agent with a minimal configuration:

```bash
node -e 'process.stdout.write(JSON.stringify({name:"Homebase briefing agent",conversation_config:{agent:{first_message:"Hi, what would you like to know?",language:"en",prompt:{prompt:"You are a concise briefing assistant."}}}}))' > .elevenlabs/agent.json

curl -sS --fail-with-body "https://api.elevenlabs.io/v1/convai/agents/create" \
  -H "xi-api-key: $ELEVENLABS_API_KEY" \
  -H "content-type: application/json" \
  --data-binary @.elevenlabs/agent.json \
  -o .elevenlabs/agent-created.json
```

The response includes the agent id. Get a browser test link with
`GET /v1/convai/conversation/get-signed-url?agent_id=<id>`, and update or delete agents with
`PATCH`/`DELETE /v1/convai/agents/{agent_id}`. Do not expose the API key through a signed URL
or in any page.

## Other capabilities

Detailed instructions are staged next to this file under `library/`. Read only the ones you
need, and ignore their setup/installation sections:

- `library/text-to-speech/SKILL.md` - models, voice settings, streaming, stitching
- `library/agents/SKILL.md` - agent configuration, tools, procedures, calls, widgets
- `library/sound-effects/SKILL.md` - effect prompting and durations
- `library/speech-to-text/SKILL.md` - transcription models and timestamps
- `library/music/SKILL.md` - composition plans and long tracks
- `library/voice-changer/SKILL.md` - speech-to-speech voice conversion
- `library/voice-isolator/SKILL.md` - isolate speech from noisy audio
- `library/dubbing/SKILL.md` - translate and dub audio or video
- `library/realtime/SKILL.md` - realtime speech-to-speech agents
- `library/speech-engine/SKILL.md` - ElevenLabs speech engine in custom agents

## Cost and safety

- Audio generation is billed per character or per generation. Keep clips short, generate once,
  and reuse files instead of regenerating them.
- Never call destructive or account-wide endpoints, rotate keys, or fetch billing data.
- Never put `ELEVENLABS_API_KEY` in the workspace output, logs, command lines that get captured,
  or the generated site.
