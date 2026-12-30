# File operations: design

2026-12-25. Status: **approved**. Supplement to `2026-12-25-smart-file-explorer-design.md`, `2026-12-25-folder-search-design.md`, and `2026-12-25-space-map-design.md`. Built on a branch off `main`.

**You chose:** use Windows' progress and name-conflict dialogs; the app calls `IFileOperation` directly in a separate worker process and keeps its own log for undo (option 1). Items marked *(proposed)* were chosen by Claude.

## Purpose
Rename, create, copy, cut, paste, delete, and undo right inside the app, so everyday work does not require going back to File Explorer *(proposed, inferred from request)*.

## Non-goals
- Drag and drop into the app or between folders, tabs, auto-refresh when another app modifies a folder.
- In-app progress display and Pause button in the status bar (deferred; Windows dialogs handle this).
- Permanent delete on user request (`Shift Delete` does nothing).
- Redo (Ctrl Y), persisting the undo log across app restarts, dimming cut items.
- Windows "New" templates (Word, Excel...), pasting images or text as files, batch rename.
- AI modifying files: MCP remains read-only.

**Considered a failure if**
- A command operates on a file other than the selected one.
- A file is permanently lost without Windows prompting first.
- Undo touches a file not created or moved by that operation, or partially completes without reporting it.
- Pressing Ctrl C, Ctrl V, or Delete in an input box affects files.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **`IFileOperation` in a worker process, custom log (chosen)** | Windows dialogs, Recycle Bin, undoable; does not block the context menu | Must write our own log and undo logic |
| Re-invoke Copy, Paste, Delete from the Windows context menu | Less code | Does not know which files changed so cannot undo; long copies may block the menu |
| Call `IFileOperation` directly in the main process | One fewer process | Buggy shell extensions or hung drives crash the whole app |

Log: the original design specified SQLite. This batch keeps it in memory, without adding a new dependency *(proposed)*.

## UI
```
[←][→][↑]  D: › Tai lieu                     [Filter by name] ...
[New ▾] | Cut  Copy  Paste  Rename  Delete
  Name                Date modified   Type   Size
...
12 items · 2 selected · Deleted 2 items  [Undo]
```

**Command bar** with text labels, below the address bar. Unavailable commands are dimmed *(proposed)*.

| Command | Shortcut | Notes |
|---|---|---|
| New folder | Ctrl Shift N | Default name "New folder", enters inline rename immediately |
| New text file | | Default name "New file.txt", enters inline rename immediately |
| Cut, Copy, Paste | Ctrl X, Ctrl C, Ctrl V | Shared clipboard with File Explorer, both ways |
| Rename | F2 | Inline edit, pre-selects the name before the extension. Enter or clicking outside saves, Esc cancels. Single item only |
| Delete | Delete | Moves to Recycle Bin |
| Undo | Ctrl Z | One press undoes one operation, newest first |

- **Right-click empty space** in the list: small in-app menu with Paste, New folder, New text file *(proposed)*.
- **While typing** in an input box, when Settings is open, or when focus is in the details pane: the shortcuts above keep their normal text meaning and do not touch files.
- **After each command:** the list reloads, preserves scroll position, and selects the newly created, pasted, or renamed item. The status bar shows what was just done along with an Undo button.
- **Rename errors** (empty name, invalid characters, name collision, file in use): keep the old name and show the reason. Changing the file extension does not prompt for confirmation *(proposed)*.

### Windows context menu
Delete, Paste, and Rename chosen from this menu are intercepted by the app and run through the app's own path so they can be undone *(proposed)*. Cut and Copy are left to Windows as they currently are. Commands from other apps (WinRAR, TortoiseGit...) are not logged.

### By view
| Command | List | Search results | Space map |
|---|---|---|---|
| Delete, Cut, Copy | Yes | Yes, including across folders | Yes (single tile) |
| Rename | Yes | Yes | No |
| Paste, New folder, New file | Yes | No | No |
| Undo | Yes | Yes | Yes |

The grouped "N small items" entry and the root folder of the Space map itself cannot be selected for deletion.

## Safety rules
- The UI only sends `id`; Rust resolves it to a path just like the current menu. Filtered-out or hidden items do not accept commands.
- Names Windows can misinterpret (trailing dots or spaces, device names) are rejected as they currently are.
- Drives without a Recycle Bin (network, some USB drives) or oversized files: let Windows prompt before permanent deletion (`FOF_WANTNUKEWARNING`). Permanently deleted items cannot be undone, and the app states this clearly.
- Pasting copied items into their source folder: creates copies with new names. Pasting cut items into their source folder: no-op.
- Pasting after Cut moves the items; once done, clear the clipboard to prevent pasting a second time.

## Undo
Each command records one log entry containing only what Windows **reported as completed**. If Stop is clicked midway, the completed portion can still be undone.

| Completed command | Undo |
|---|---|
| Rename | Rename back to the old name |
| Create | Move to Recycle Bin |
| Copy | Move the newly created copies to Recycle Bin |
| Move | Move back to the original folder |
| Delete | Restore from Recycle Bin to the original location |

- **Overwrites and folder merges:** files that were "Replaced" cannot be recovered. Undo does not delete the replacement files or pre-existing folders; it only processes newly created items and reports "N overwritten items cannot be recovered".
- **Changed since then** (file size or modification date changed, newly created folder now has contents, item is no longer there, Recycle Bin was emptied): skip that item and report the skipped count.
- **Copied or newly created folder that later had other items added inside:** skip the entire folder.
- **Drives without a Recycle Bin:** undo never permanently deletes; items that would need deletion on such a drive are skipped.
- **Original location already has a file with the same name:** Windows dialog prompts.
- Keep up to 50 operations *(proposed)*. A used log entry is discarded, even if only partially undone.

## Processes
- Each command runs in **its own worker process**, then exits. Long copies do not block other commands, context menus, or opening files; multiple copies can run in parallel.
- Closing the app during a copy: the worker process finishes along with its dialog.
- Worker process crashes midway: report an error, reload the list, do not retry automatically.
- Windows dialogs must appear in front of the app window.

## Testing
- Rust: run for real in a temp folder with dialogs suppressed. Cover every command, its undo, and every "skip" case. Never touch files outside the temp folder; delete tests clean their own items from the Recycle Bin.
- UI: keyboard shortcuts, especially verifying they do not fire while typing; inline rename; commands dimmed accurately per view.
- Manual testing: name-conflict dialog, progress and Stop, cut in app then paste in File Explorer and vice versa, delete on USB.

## Constraints
UI text is in Vietnamese. Startup and browsing must not get slower (first row under 100 ms, scroll p95 at most 20 ms).

## Left to the implementer
Protocol between the app and worker process, how the clipboard is set, how Windows context menu commands are intercepted, module layout.
