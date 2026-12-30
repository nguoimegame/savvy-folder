# Free up disk space (WIN-13)

2026-12-29. User request: "add a free up disk space feature like Windows". The choices below were made by Claude, per the instruction to decide the design autonomously.

**Goal:** from a drive, immediately see how much deletable junk exists by category, check items, and delete them, like Windows Disk Cleanup.

## Approach

| Approach | Pros | Cons |
|---|---|---|
| **App scans a fixed list of junk categories itself; items needing admin rights open Disk Cleanup (chosen)** | Know for certain what gets deleted, testable, Vietnamese UI text | Fewer categories than Windows for the non-admin part |
| Call Windows COM cleaners (`IEmptyVolumeCache`) | Same categories as Windows | Each cleaner is external code, no way to know ahead of time what it deletes (one deletes Downloads), cannot be tested safely |
| Just open `cleanmgr.exe` | Very little work | Not an app feature |

## Implementation

| Part | Implementation |
|---|---|
| Entry point | Right-click menu on a drive in the sidebar: "Free up space…". Command palette: same name, targeting the open folder's drive (`C:` if none) |
| Dialog | One row per category: checkbox, name, description, size. Empty categories are hidden. Button: "Delete permanently (total)" |
| Temporary files | `%LOCALAPPDATA%\Temp`, only files created and modified more than 7 days ago (Disk Cleanup's rule). Checked by default |
| Thumbnails | Explorer's `thumbcache_*.db`. Checked by default; Windows recreates them automatically |
| Graphics cache | `D3DSCache`. Checked by default |
| Temporary Internet Files | Only `INetCache\IE`. Sibling folders hold open Outlook and Word attachments, so they are untouched. Checked by default |
| Error reports | `WER`, `CrashDumps`. Unchecked by default: developers may need them |
| Recycle Bin | For that drive only. Unchecked by default: it is user data |
| System files | "Clean up system files…" button on the system drive opens Disk Cleanup with administrator privileges (Windows Update, previous Windows installations, etc.) |

- Scanning and deleting share one traversal loop, so the numbers shown match what gets deleted.
- Does not follow junctions or symlinks. Files in use are left behind and their count is reported.
- Deletes permanently, bypassing the Recycle Bin, because moving to the Recycle Bin frees no space. The dialog states this clearly.
- The UI sends only category names, never paths.

## Non-goals

- Cleaning the Downloads folder: those are user files. "Clean up this folder" and "Find duplicate files" already exist and are both undoable.
- Scheduled automatic cleanup (Storage Sense): Windows already has this.
- Relocated `%TEMP%`: this variable can point to any folder, so deleting through it is unsafe.
