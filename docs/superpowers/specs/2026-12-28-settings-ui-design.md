# Settings screen and context menu customization: design doc

2026-12-28. Status: decided autonomously by Claude per instructions not to pause for per-batch approval.

## Purpose
The old Settings panel was a narrow single column cramming everything together, making items hard to find. The context menu was long and had no way to hide unused commands.

## Scope
- Settings is a large centered dialog with categories on the left: Appearance, Display, Context menu, System, AI. On narrow windows, categories move to a horizontal bar at the top.
- Each setting is one row: label, a one-line explanation when needed, and a toggle on the right. Changes apply immediately.
- Theme picker uses cards with color previews instead of a dropdown list.
- Close via button, Esc, or clicking outside. Focus moves into the dialog on open, returns to the previous element on close, and Tab stays trapped inside.
- Broken viewers and corrupted settings notices live under System; the category shows a dot indicator when issues exist.
- **Context menu:** toggle individual commands for the file/folder menu (shared across List, search results, and Space map) and the folder background menu. Includes a Show all button.
- "Show more options…" is always shown, so hidden commands remain reachable and the menu is never empty.
- Hiding "Other apps" also skips querying third-party app commands.

## Non-goals
Reordering commands, adding custom commands, hiding individual third-party commands, or customizing the sidebar, Home, and Recycle Bin menus. Shortcuts for hidden commands still work.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **Categorized dialog (chosen)** | Shows all groups clearly, enough room for the command list | Covers the center of the window |
| Keep narrow column, add collapsible sections | Minimal changes | Still requires long scrolling |
| Dedicated page in a tab | Widest layout | Needs a new virtual page type, loses current place |

## Architecture
Store the list of **hidden** commands in `sfe.prefs` (`menuHidden`), so commands added in the future are shown by default. Filter in one place: `menu/commands.ts`, also removing redundant separators.
