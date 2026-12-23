# Task Templates Specification

## Purpose
Let users define reusable task briefs, pick them when starting a session, pre-select their skills, and snapshot them so sessions stay stable across task edits.

## Requirements

### Requirement: Task template management

The system SHALL let the user create, list, update, and delete reusable task templates. Each task MUST have a non-empty name, non-empty instructions, an optional description, and a list of skill names validated against the skill catalog. Names MUST be at most 120 characters, descriptions at most 500, and instructions at most 20,000. Unknown tasks MUST return not-found. Deleting a task MUST NOT delete or modify sessions created from it.

#### Scenario: Create a task

- **WHEN** the user creates a task named `Tender analysis` with instructions and the `firecrawl` skill
- **THEN** the task is stored and returned by `GET /api/tasks`
- **AND** its skills include `firecrawl`

#### Scenario: Reject invalid tasks

- **WHEN** a task is submitted with an empty name or instructions, or an unknown skill
- **THEN** the request is rejected with a validation error

#### Scenario: Update and delete

- **WHEN** the user updates a task
- **THEN** the stored name, description, instructions, and skills change
- **AND** deleting the task removes it from the list
- **AND** sessions created from it remain readable with their snapshot

### Requirement: Starter templates

The Tasks page SHALL offer editable starter templates for **Generate a report** and **Public tender analysis** when no tasks exist. Using a starter MUST prefill the create form without inserting a task automatically.

#### Scenario: Start from an example

- **WHEN** the task list is empty and the user chooses `Generate a report`
- **THEN** the create form opens with the starter's name, description, instructions, and skills prefilled
- **AND** nothing is saved until the user submits

### Requirement: Task selection in the New Session dialog

The New Session dialog SHALL allow choosing a task or no task. Choosing a task MUST pre-select its skills, which remain adjustable, and MUST show a preview of its instructions. The task name and instructions MUST be snapshotted on the session at creation so later task edits or deletion do not change that session. Sessions MUST expose their task id and name.

#### Scenario: Choose a task

- **WHEN** the user selects a task in the New Session dialog
- **THEN** the task's skills become selected
- **AND** the dialog shows the task description and an instruction preview
- **AND** the user can add or remove skills before starting

#### Scenario: Snapshot the task

- **WHEN** a session is created with a task and the task is later edited or deleted
- **THEN** the session keeps the original task name and instructions
- **AND** its task badge still names the original task
