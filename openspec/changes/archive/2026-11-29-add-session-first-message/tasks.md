## 1. Title summarizer

- [x] 1.1 Add a shared `title` module that summarizes a prompt into a bounded title.
- [x] 1.2 Use the first usable sentence, skip abbreviation and decimal points, and never split a word.
- [x] 1.3 Strip leading Markdown markers and conversational lead-ins.
- [x] 1.4 Replace the duplicate truncation helpers in `repo` and `services::sessions`.
- [x] 1.5 Add unit tests for sentences, Markdown, lead-ins, decimals, emails, empty prompts, and truncation.

## 2. New Session dialog

- [x] 2.1 Replace the `Title` field with a required `First message` textarea.
- [x] 2.2 Create the session and append the first turn from the dialog, then open the session.
- [x] 2.3 Allow `useCreateTurn` to target a session id supplied with the call.
- [x] 2.4 Disable starting until a message is entered and show progress while pending.
- [x] 2.5 Keep the dialog open with the error and a link to the created session when the first turn fails.
- [x] 2.6 Update frontend tests for the new flow, validation, and partial failure.

## 3. Verification

- [x] 3.1 Run backend tests, frontend lint/tests, and the production build.
- [x] 3.2 Start a session from the browser and confirm the derived title, queued turn, and navigation.
