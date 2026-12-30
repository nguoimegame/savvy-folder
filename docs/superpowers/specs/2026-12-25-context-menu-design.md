# Context menu: design

Date: 2026-12-25. Status: **approved**. Replaces the "Windows context menu" section in `2026-12-25-file-operations-design.md`. Items marked *(proposed)* were chosen by Claude.

## Purpose
Right-clicking shows the menu immediately, visually consistent with the app. Previously the app waited for Windows to gather all commands before showing it: 80-210 ms per click, up to 489 ms for a newly seen file type, plus up to 1.5 seconds right after app startup.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **Custom-rendered menu, third-party commands loaded asynchronously (chosen)** | Instant display, follows theme, compact | More work; some extensions only run properly in the Windows menu |
| Keep Windows menu, add dark mode and pre-warm on selection | Less work | Right-clicking an unselected file still blocks; hard to match UI styling |

## UI
- **Files and folders:** Open (single selection) · Cut, Copy, Paste into folder (single folder, in List view) · Rename (single item), Delete · Properties, Other apps ▸, Show more options…
- **Tiles on Space map:** same as above, without Paste and Rename. If the tile is the currently open folder itself, hide Cut, Copy, and Delete.
- **Empty area:** Paste, New folder, New text file.
- Includes icons, right-aligned shortcuts, and theme styling. Stays within the window bounds; scrolls internally if too tall.
- Arrow keys, Home, End, Enter, Esc; Right/Left arrows open and close submenus. Focus returns to its previous element on close.
- Clicking outside, scrolling outside, resizing the window, switching to another app, or refreshing the list (invalidating `id`) closes the menu.

**Other apps** loads in the background as soon as the menu opens. While loading, it displays "Loading…"; other items do not shift. Commands already present in the app's menu are filtered out. Errors or empty results are stated clearly inside the submenu.

**Show more options…** is the previous native menu, for commands that only work there.

## Constraints
- Menu appears in under 50 ms from the click, even right after app startup.
- Delete, Rename, and Paste go through the app's pipeline so they can be undone.
- Invoking a command from a menu runs on that menu's exact files, even if another menu was loaded afterward.
- Extensions run only in a helper process. Loading commands must not block Open and Properties, so those two have a separate helper process *(proposed)*.
- Items across multiple folders: Cut, Copy, and Delete work; "Other apps" and "Show more options…" explain why they are unavailable.

## Non-goals
Customizing menu items, context menu for the sidebar, type-ahead jump to menu items.
