## 1. Provider title call

- [x] 1.1 Add `suggest_session_title` to the provider service using `/chat/completions`.
- [x] 1.2 Instruct the model for a 3–8 word title and cap the prompt excerpt.
- [x] 1.3 Time out after 8 seconds and return no title instead of failing.
- [x] 1.4 Clean replies to a single line, stripping quotes, `Title:` prefixes, Markdown, and trailing punctuation.
- [x] 1.5 Log a warning when generation is skipped or fails.

## 2. Session integration

- [x] 2.1 Use the generated title when a session without a title receives its first turn.
- [x] 2.2 Keep the derived title as the fallback and never block the turn.
- [x] 2.3 Add unit tests for cleaning and capping generated titles.

## 3. Verification

- [x] 3.1 Confirm a generated title from a real prompt through the API.
- [x] 3.2 Confirm the fallback title and warning with an unreachable provider.
- [x] 3.3 Run backend tests and rebuild the running backend.
