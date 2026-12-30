# Tabs, new window, pinned folders: design

2026-12-28. Status: **approved**. Batch 1A of `docs/feature-tracking.md` (NAV-1, 2, 3, 7).
Items marked *(proposed)* were chosen by Claude.

## Purpose
Open multiple folders at once and jump back to frequently used locations quickly, like File Explorer.

## Scope
- **Tabs:** tab strip above the address bar. `Ctrl T` opens a new tab in the current folder, `Ctrl W` closes it, `Ctrl Tab` / `Ctrl Shift Tab` switches tabs. Middle-click a folder (list, sidebar, breadcrumb) to open it in a new tab without switching to it. Middle-click a tab to close it. Closing the last tab closes the window.
- Each tab keeps: path, Back/Forward history, sort order, show hidden files, view mode, filter, search query, selection, and scroll position *(proposed)*.
- **Context menu** on folders (including in the sidebar): "Open in new tab", "Open in new window", "Pin to sidebar" or "Unpin".
- **New window:** `Ctrl N`. Launches another app instance with `--open <folder>`.
- **Pins:** pinned items appear below the built-in folders in the sidebar, stored in `settings.json`. Missing pinned folders remain visible and report an error when clicked, like regular folders *(proposed)*.
- **Tab persistence:** launching the app without `--open` restores open tabs and the active tab. Only path, sort order, and show hidden files are saved *(proposed)*. Windows opened with `--open` neither read nor write this list.

## Non-goals
Dragging to reorder tabs, tearing off a tab into a window, reopening closed tabs, dragging folders into pinned items.

**Considered a failure if** a command (delete, paste, rename) runs against another tab's folder, or app startup becomes noticeably slower.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **Only the active tab holds a session; switching tabs reloads (chosen)** | No changes to Rust session handling, no extra RAM, listing is always fresh | Very large folders must wait; Space map and search may re-scan |
| Keep a session per tab | Instant switching | Must change session management, RAM grows with tab count |

## Technical notes *(proposed)*
- Tab state lives in the UI. Tab persistence uses WebView2 `localStorage`, adding no Rust commands.
- Pins: `Settings.pins` and `pin`, `unpin` commands; `places` also returns `pinned`.
- `new_window(path)` command runs `current_exe --open <path>`.
