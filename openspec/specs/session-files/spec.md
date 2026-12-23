# Session Files Specification

## Purpose
Store user attachments per session, keep them safe and bounded, expose them through the API and console, and make them available to the agent at `/workspace/files` on every turn.

## Requirements

### Requirement: Session attachment API

The system SHALL store user attachments per session in the session workspace under `files/` and expose them through the API: upload raw bytes with a `name` query parameter, list metadata, download bytes, and delete. Unknown sessions and missing files MUST return not-found, and invalid uploads MUST return a validation error. Listing MUST return each file's name, byte size, and modification time.

#### Scenario: Upload a file

- **WHEN** the user uploads bytes to `POST /api/sessions/{id}/files?name=notes.txt`
- **THEN** the file is stored in the session workspace and the API returns its metadata
- **AND** the session's file list includes it

#### Scenario: Download and delete

- **WHEN** the user downloads a stored file
- **THEN** the response contains the original bytes with a content type from the file extension
- **AND** deleting the file removes it from storage and the list

#### Scenario: Unknown session or file

- **WHEN** the session does not exist, or the named file is absent
- **THEN** the API returns not-found

### Requirement: Attachment safety and limits

The system SHALL reject empty uploads and file names that are empty, contain path separators, control characters, or `:`, exceed 200 characters, or use Windows-reserved stems. Duplicate names MUST receive a numbered suffix without overwriting the existing file. Uploads MUST be written atomically and MUST enforce a per-file limit, a per-session total limit, and a maximum file count. Listing, download, and deletion MUST operate only on regular files and MUST NOT follow symlinks.

#### Scenario: Reject unsafe names

- **WHEN** an upload names a file `../evil.txt`, `a/b.txt`, `CON.txt`, or an empty name
- **THEN** the request is rejected with a validation error

#### Scenario: Deduplicate a name

- **WHEN** a session already contains `notes.txt` and another `notes.txt` is uploaded
- **THEN** the new file is stored as `notes (1).txt`
- **AND** the existing file is unchanged

#### Scenario: Enforce limits

- **WHEN** an upload exceeds the per-file limit, the per-session total, or the file count
- **THEN** the request is rejected with an error naming the limit
- **AND** no partial file remains

### Requirement: Agent access to attachments

Attachments MUST be available to the agent at `/workspace/files` on every turn, because the session workspace is mounted at `/workspace`. The runtime system prompt MUST direct the agent to inspect attachments when relevant and to treat them as read-only. Attachments MUST persist across turns, MUST NOT be captured as run artifacts, and MUST be removed with the session.

#### Scenario: Read an attachment in a turn

- **WHEN** a turn starts in a session with attachments
- **THEN** `/workspace/files` contains them
- **AND** the system prompt names that directory and its read-only expectation

#### Scenario: Attachments survive turns

- **WHEN** the user sends a follow-up turn
- **THEN** previously uploaded files are still available

### Requirement: Console attachment controls

The session view SHALL show a files panel with the file name, size, upload time, and download and remove actions, plus a file picker and drag-and-drop upload. The New Session dialog SHALL accept optional attachments and upload them before sending the first turn. Upload and removal errors MUST be shown without discarding the rest of the form.

#### Scenario: Attach from the session view

- **WHEN** the user selects or drops files on the session view
- **THEN** they are uploaded to the session
- **AND** the panel lists them with size and time

#### Scenario: Attach while starting a session

- **WHEN** the user attaches files in the New Session dialog and starts the session
- **THEN** the files are uploaded before the first turn is queued
- **AND** the agent receives them in that turn

#### Scenario: Remove an attachment

- **WHEN** the user removes a file from the panel
- **THEN** it disappears from the list and the session workspace

#### Scenario: Upload failure

- **WHEN** an upload is rejected
- **THEN** the panel shows the error
- **AND** files that were already stored remain listed
