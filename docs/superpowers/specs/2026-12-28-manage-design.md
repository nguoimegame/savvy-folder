# Batch 3: cleanup and management

2026-12-28. The user asked to implement everything without asking back: all choices below were made by Claude.

| Code | Approach |
|---|---|
| FIND-8 | Duplicate files in the current folder and subfolders: same size, then partial SHA-256 of the beginning, then full file. Grouped review view with all copies except the first selected by default; never deletes an entire group; goes to the Recycle Bin and can be undone. |
| OPS-17 | Compare two panes by relative path (size, date modified). Select rows and copy to the other side; Windows prompts on overwrite. Never deletes anything. |
| VIEW-16 | Six colors, stored in app settings by path (not written to files). Set from the details pane and command palette; color dot in the listing; "Show labelled items only" lists labelled items in the current folder. Renaming outside the app does not carry the label over. |
| VIEW-17 | Flat view is a search matching all files (`file:`), so selecting, copying, and deleting work just like search results. |
| OPS-18 | Session shelf, persisted across restarts: add selected items, then copy or move all of them into the current folder. |
| OPS-19 | When delete, rename, or move fails: query Windows Restart Manager and include the locking app's name in the error message. Applies to files only, not folders. |
| PREV-8 | "Checksums" button in the details pane: MD5 and SHA-256, with a paste box to compare. |
