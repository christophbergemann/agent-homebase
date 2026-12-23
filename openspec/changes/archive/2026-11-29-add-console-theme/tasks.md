## 1. Dependencies and theme tokens

- [x] 1.1 Add Radix packages for tabs, dialog, checkbox, switch, and toggle group.
- [x] 1.2 Remap the slate and cyan token scales to a black-and-green console palette in `index.css`.
- [x] 1.3 Add the faint grid backdrop, green glow, selection color, and matching scrollbars.

## 2. Shared components

- [x] 2.1 Add `components/ui.tsx` with themed Checkbox, Switch, Tabs, ToggleGroup, and Dialog wrappers.
- [x] 2.2 Add a full-screen dialog variant for the expanded site preview.
- [x] 2.3 Replace the raw expanded-preview overlay in `SitePreview` with the dialog.

## 3. Page adoption

- [x] 3.1 Move `New session` into a Radix dialog with skill checkboxes.
- [x] 3.2 Move turn output switching to Radix tabs in `SessionDetailPage`.
- [x] 3.3 Replace the stored-key checkbox with a Radix switch in `SettingsPage`.
- [x] 3.4 Replace run status filter buttons with a Radix toggle group in `RunsPage`.
- [x] 3.5 Restyle the wordmark, footer, and status pills for the theme.

## 4. Verification

- [x] 4.1 Update frontend tests for the switch and tab roles and add a `ResizeObserver` mock.
- [x] 4.2 Run frontend lint, tests, and the production build.
- [x] 4.3 Verify the themed pages and dialogs in the browser with no console errors.
- [x] 4.4 Raise muted-text, border, and field contrast after review.
