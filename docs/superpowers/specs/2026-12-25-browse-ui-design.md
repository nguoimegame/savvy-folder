# File browser view: UI improvements and code optimization

Date: 2026-12-25. Status: **approved** ("proceed as proposed"). Supplements `2026-12-25-smart-file-explorer-design.md`, section 4.

## Purpose
Bring the file browser view in line with the mockup: navigate between folders, distinguish file types visually, support keyboard navigation, and hold up in narrow windows. Fix wasteful code and minor bugs found during review.

## Non-goals
Tabs, dual pane, copy, move, rename, delete, undo, Ctrl K search bar, and AI in the UI. The app still does not write to user files.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| Tweak colors and icons only | Fast | Still cannot navigate between folders |
| **Read-only browser view matching mockup (chosen)** | Usable for everyday browsing | No file operations yet |
| Build file operations and tabs right away | Closer to phase 2 | Modifies real files, needs its own design |

## UI
- **Top bar:** Back, Forward, Up to parent folder, clickable breadcrumb path (Ctrl L to type), name filter box (Ctrl F), show hidden files, Refresh (F5), Settings.
- **Sidebar:** Downloads, Documents, Desktop, Pictures, User folder; drives with free space.
- **List:** color-coded icons by type, human-readable Type column. Arrow keys, Home, End, PageUp, PageDown, Shift for range selection, Ctrl A, Enter to open, Backspace to go up to parent, Esc to clear selection.
- **Details pane:** icon, name, type, size, date modified, followed by the viewer if available.
- **Narrow windows:** below 1080 px hides the details pane; below 760 px hides the sidebar, date column, and type column.
- **Safety:** after filtering or hiding files, items no longer visible are deselected and excluded from context menus and drag-and-drop.

## Code
- The list caches at most 20 pages (4,000 rows); failed page loads retry up to 3 times.
- The action registry computes descriptions once at startup.
- Themes are re-applied only when actually changed.
- Consolidate file attribute constants and Windows timestamp conversion into one place.

## Preserved constraints
UI text in Vietnamese. First row visible under 100 ms, scroll p95 at most 20 ms, idle RAM under 300 MB. No new dependencies.
