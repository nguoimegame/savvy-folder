# A more useful Home page (NAV-24 to NAV-27)

## Intent
Home only listed Quick access, Favorites and a flat list of 30 file names. It should be the place to pick up work again: find a recent file quickly, return to a recent folder, see which drive is filling up, and start the cleanup tools.

## Approaches
- **Extend the current page with more sections (chosen).** Keeps one scrolling page, reuses `places`, the existing dialogs and translated strings.
- Free-form widget dashboard (drag, resize): much more state and UI for a page people glance at.
- A separate "Recent" page: splits what belongs together and adds another sidebar entry.

The user asked for "more functions" without a list and has a standing request to decide designs without asking, so the scope below is our call.

## Behavior and implementation

| Code | Behavior | Implementation |
|---|---|---|
| NAV-24 | Drives with free space on Home. Right-click a drive or folder: new tab, new window, Space map, find duplicates; pin or unpin folders; free up space on drives. Files can be dropped on them | `places`, existing dialogs, `data-drop` |
| NAV-25 | Recent folders: the 8 latest folders opened in the app, minus those already in Quick access and drive roots. Can be removed one by one or all at once | `nav/visited.ts` in `localStorage`; `missing_dirs` hides deleted ones |
| NAV-26 | Recent files: grouped by day opened, thumbnails, time, filter by type; copy path; remove from Recent | `home` returns the shortcut's time; `home_thumb`; `forget_recent` deletes the shortcuts in Windows' Recent folder, never the file |
| NAV-27 | Filter box over the whole page (Ctrl F, ignores accents), tool buttons, collapsible sections that stay collapsed | `home/Home.tsx`, `sfe.home` in `localStorage` |

- `home_thumb` only draws files the Home page has listed, on a drive letter: the webview must not be able to read any path, and an offline network share must not hang.
- Removing from Recent changes the list File Explorer shows too, the same as its own "Remove from Recent".

## Non-goals
- Reordering or resizing sections: collapsing covers the need so far.
- Copy, cut and delete of files from Home: those commands work on listing sessions; "Open file location" leads there.
- File sizes: Favorites may be on a network share, which Home must not query.
