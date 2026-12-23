## ADDED Requirements

### Requirement: Provider model selectors

The console SHALL populate the default-model field in Settings and the per-turn model override from the provider model list. The Settings field MUST offer a refresh action and fall back to manual entry when discovery fails or provider settings are not yet saved. The session override MUST include a `Provider default` option and keep a currently selected id visible even if the provider no longer lists it.

#### Scenario: Default model dropdown

- **WHEN** provider settings are configured and models are available
- **THEN** the Settings default-model field is a dropdown of those ids
- **AND** the current model is selected
- **AND** Refresh models reloads the list

#### Scenario: Manual fallback

- **WHEN** model discovery fails or provider settings are not configured
- **THEN** the field accepts a manually entered model id

#### Scenario: Session model override

- **WHEN** the user opens the session composer with models available
- **THEN** the override dropdown lists `Provider default` first
- **AND** the user can choose any available model for that turn
