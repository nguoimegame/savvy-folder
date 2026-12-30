# Thumbnails, real icons, and view modes (batch 2B: VIEW-2 to 5)

- Images are rendered by `IShellItemImageFactory` in a separate `sfe-shell-host.exe --thumbs` process: if a third-party renderer crashes or hangs (over 10 seconds), only that process is discarded. The alternative (rendering in-process) is slightly faster, but a broken extension would crash the entire app.
- Online-only files fetch icons only, so they are not downloaded. Folders keep the app's themed icon.
- View modes: Details, Compact, List, Medium/Large/Extra large icons, Tiles, Content. Switch via "View" or Ctrl Shift 1,2,3,5,6,7,8,9. Each tab remembers its view mode. "List" lays out items in rows (File Explorer uses columns) to share the same scrolling mechanism; "Small icons" is omitted because it would duplicate this mode.
