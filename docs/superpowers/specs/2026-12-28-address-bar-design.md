# Address bar, history, shortcuts (batch 1B: NAV-8 to NAV-13)

## Intent
Navigate to a location via the address bar and mouse as fast as File Explorer, and avoid bouncing out of the app when double-clicking a folder shortcut. Approved 2026-12-28.

## Behavior
- Autocomplete while typing: up to 10 subfolders matching by prefix; `↑` `↓` select, `Tab` completes (appending `\`), `Enter` navigates. Hidden folders appear only when "Show hidden files" is enabled or the input starts with `.`.
- Address history: when the input just opened (nothing typed yet), show the 20 most recently typed addresses; persisted across restarts. Non-existent addresses are not saved.
- `›` chevron: clicking opens a dropdown of subfolders of the segment to its left; the subfolder on the current path is highlighted.
- `%VAR%` and `shell:name` resolve to real paths. Unknown variables remain untouched. Virtual locations (`shell:RecycleBinFolder`) report "cannot be viewed in this app yet".
- Mouse buttons 4 and 5: Back, Forward.
- Right-click Back / Forward: up to 15 entries, click to jump directly.
- Shortcuts to folders open inside the app; other shortcuts open as before.

## Out of scope
Middle-clicking shortcuts, shortcuts in Space map, autocomplete for network paths before the share name is typed.

## Approach
One clean design: the backend handles Windows-specific work (expanding addresses, listing subfolders, reading shortcut targets), and the UI reuses the existing `Menu`; address history is stored in `localStorage` like tabs. Reading shortcuts only extracts the recorded target path without calling `Resolve` (avoiding dialogs and search stalls).
