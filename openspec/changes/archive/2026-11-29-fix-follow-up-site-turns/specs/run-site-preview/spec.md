## MODIFIED Requirements

### Requirement: Sandboxed preview

The frontend SHALL embed the run's site in an iframe with `sandbox="allow-scripts allow-downloads"` and `referrerPolicy="no-referrer"`. It MUST NOT grant same-origin, top-navigation, popup, or form capabilities. It MUST allow user-initiated downloads. The site MUST NOT be able to access the parent DOM, application cookies, or application storage.

#### Scenario: Iframe is sandboxed

- **WHEN** the run detail renders an available site
- **THEN** the iframe uses `allow-scripts allow-downloads` and the referrer attribute
- **AND** the iframe has no same-origin permission

#### Scenario: Site downloads work

- **WHEN** the user activates a download link or export in the site
- **THEN** the browser may save the generated file
- **AND** the sandbox still prevents access to application cookies and storage

#### Scenario: Site cannot reach the app

- **WHEN** site JavaScript attempts to read the parent frame, cookies, or application storage
- **THEN** the browser blocks the access
- **AND** the site continues to run in an opaque sandboxed origin

#### Scenario: New tab remains sandboxed

- **WHEN** the user opens the site in a new tab
- **THEN** the response security policy keeps the document sandboxed with scripts and downloads
- **AND** the site still cannot access application storage
