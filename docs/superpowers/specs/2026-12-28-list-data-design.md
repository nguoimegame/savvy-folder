# Accurate and complete file list (batch 2A: VIEW-1, 7, 11, 12)

- The active folder is watched with `FindFirstChangeNotificationW`; on change, it reloads after 300 ms. Existing items keep their `id`, so selection, inline rename, and scroll position are preserved. Search results do not auto-refresh. Only the app's own session watches folders; AI commands perform a one-shot read.
- Sort by Type: by file extension then name, with folders still first.
- "Hide file extensions" only changes displayed text; renaming still shows the extension. "Show protected system files": files that are both hidden and system only appear when both toggles are enabled. Applies only to List view for now, not yet to search or Space map.
- OneDrive status (online-only, available on this device, always keep on this device) is read from file attributes, only for folders inside `%OneDrive%`.
