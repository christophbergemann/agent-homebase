## Why

The console shell was built from raw HTML controls with an ad-hoc slate/cyan palette. That made overlays, tabs, and toggles inconsistent, inaccessible in places, and visually disconnected from a terminal-style control plane. A shared component layer and a single dark theme keep the UI coherent as pages grow, without changing any session, queue, run, skill, or access-control behavior.

## What Changes

- Adopt Radix UI primitives for interactive chrome: tabs, dialogs, checkboxes, switches, and filter toggle groups, wrapped in themed components in `frontend/src/components/ui.tsx`.
- Replace the raw `New session` inline form with a Radix dialog, the turn `Built output`/`Agent response` switch with Radix tabs, the stored-key checkbox with a Radix switch, run status filters with a Radix toggle group, and the expanded site preview with a Radix dialog.
- Define a black-and-green console palette in `frontend/src/index.css` by remapping the existing slate/cyan token scale, plus a faint grid backdrop, green selection color, and matching scrollbars.
- Retheme status pills so active states use green instead of blue.
- Keep a restrained Matrix influence: dark green hairlines, mono wordmark, and a subtle grid, with no animated effects or overt references.

## Capabilities

### New Capabilities

- `web-console`: Shared theming tokens and Radix-based interaction components for the single-page frontend.

### Modified Capabilities

- None.

## Impact

- **Frontend**: new dependencies (`@radix-ui/react-tabs`, `@radix-ui/react-dialog`, `@radix-ui/react-checkbox`, `@radix-ui/react-switch`, `@radix-ui/react-toggle-group`); new `components/ui.tsx`; changes to `Layout`, `SessionsPage`, `SessionDetailPage`, `SettingsPage`, `RunsPage`, `SitePreview`, and `StatusBadge`; theme tokens in `index.css`.
- **Tests**: frontend tests updated for switch and tab roles, plus a `ResizeObserver` mock in the test setup.
- **Behavior**: no API, storage, queue, skill, or authentication changes; all existing flows keep their semantics.
