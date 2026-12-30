# Home page, folder tree, more sidebar locations (batch 1C: NAV-4, 5, 6)

## Intent
Provide a starting point to return to frequent items, drill into folders directly from the sidebar, and expose locations File Explorer already shows. Approved 2026-12-28.

## Behavior
- **Home**: first item in the sidebar (internal path `sfe:home`). Three sections: Quick access (standard and pinned folders), Favorites, Recent (30 files from Windows' Recent folder, only those still existing on disk). Double-click or Enter to open. Right-click: Open, Open file location, add or remove Favorites.
- **Favorites**: added by right-clicking a file ("Add to Favorites"), stored in `settings.json`.
- Home has no filter, search, Space map, or file commands. The app still opens on the previous session's tabs.
- **Folder tree**: expand arrows next to drives, standard folders, and pinned folders; expanding reads subfolders (respecting "Show hidden files"). The tree does not auto-expand to follow the active folder.
- **New locations**: Music, Videos, OneDrive (when present), Linux (WSL distros, excluding `docker-desktop*`).

## Implementation
Tree: expand arrows directly on existing items (chosen), instead of a separate tree pane rooted at "This PC" (takes up space, duplicates the sidebar). Home is a special "path" so tabs, history, and Back work as usual.

## Out of scope
Recycle Bin (batch 5), This PC and Network (batch 8); NAV-6 is only partially done.
