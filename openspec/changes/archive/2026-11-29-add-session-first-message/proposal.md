## Why

The New Session dialog asked for a title and then dropped the user into a session with no prompt. Users often typed the actual task into the title field and forgot to send it, leaving sessions named after work that never ran. Starting with the first message in the dialog, and deriving the title from that message, removes the confusion.

## What Changes

- Replace the optional `Title` field in the New Session dialog with a required `First message` field.
- Submit the first message as the session's first turn as part of starting the session, then open it.
- Summarize the session title from the first message: use its first usable sentence, strip Markdown markers and conversational lead-ins, and cap the result at a word boundary.
- Handle a partially completed start: if the session is created but the turn cannot be queued, keep the dialog open, show the error, and link to the created session.
- Share one title summarizer between the API-created-session path and the migration path instead of two duplicate truncation helpers.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `agent-sessions`: Session titles are summarized from the first prompt rather than truncated raw text.
- `web-console`: The New Session dialog collects the first message instead of a title.

## Impact

- **Backend**: new `title` module with `summarize_prompt`, used by session creation and the legacy-run migration; unit tests for sentence selection, Markdown, lead-ins, decimals, email addresses, and truncation.
- **Frontend**: `SessionsPage` starts a session by creating it and appending the first turn; `useCreateTurn` accepts a session id per call so it can be used before the session is committed to state.
- **Behavior**: No API contract removals — `POST /sessions` still accepts an optional title, and `POST /sessions/{id}/turns` is unchanged.
