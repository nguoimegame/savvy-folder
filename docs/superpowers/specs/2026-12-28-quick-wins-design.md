# Batch 1 of the third pass: design

2026-12-28. The user asked to do all of them without asking back: all choices below were made by Claude.

| Code | Implementation |
|---|---|
| NAV-23 | `useTabs` keeps the 10 most recently closed tabs (path and view mode). Ctrl Shift T reopens. Dragging a tab out to a new window does not count as closing. |
| WIN-12 | "Terminal" button and in the command palette. Runs `wt.exe -d .` with the current folder as the working directory, falling back to `powershell.exe`. The path does not go through the command line, because `wt` treats `;` as a command separator. Rejected inside ZIP archives. |
| PREV-6 | Space when one item is selected: large overlay preview, reusing the Details pane viewer. Space or Esc closes it, arrow keys still switch items. Online-only files do not auto-download. |
| VIEW-15 | "Folder sizes" option in View, off by default. Computes only visible rows, two folders at a time; skips junctions, symlinks, and online-only files. Comparison bar scales to the largest computed folder. Does not sort by this value. |
| NAV-22 | Ctrl Shift P opens the command palette, filtering accent-insensitively. Ctrl K remains search subfolders. |
| OPS-15 | "Batch rename…" button when two or more items are selected: find/replace (with regex), pattern `{name} {n} {date}`, start number, case conversion, per-row preview. Duplicate or invalid names disable the Apply button. Rust re-validates and runs as one undo entry. F2 keeps the old behavior. |
| NAV-21 | Second pane is a compact list (path, parent button, table). Ctrl Shift D or "Dual pane" button. Clicking a pane directs keys to that pane. "Copy to other pane" (Ctrl Shift 0 is unused; F6 copies, Shift F6 moves). The second pane has Enter, Backspace, copy, cut, paste, delete, drag-and-drop; no Space map, search, or tabs. |
