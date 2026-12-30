# Second batch of smart features

Date: 2026-12-29. The user asked to implement all 8 items in sequence until done; all choices below were made by Claude.

**Common:** everything runs locally on this machine. The app only modifies files when the user selects them and confirms; moves and deletes go through `FileOp` so they can be undone. Online-only files, hidden items, system items, and links are never read or touched.

| Code | Approach | Alternatives considered |
|---|---|---|
| FIND-9 | Background index, **off by default**. User picks folders. One background thread reads images, PDFs (OCR), and documents (vectors, if an embedding model is enabled) in small batches, only when the machine has been idle for 60 seconds. Shares the `ocr.json` and `embed-*.json` caches with search; writes merge under a lock. Search now only caps the number of **unread** files; already-read files are all checked. | Windows service running even when the app is closed (extra install, permissions); reading immediately on file change (requires watching the whole tree). |
| OPS-23 | Sorting rules in Settings: source folder, conditions (extension, text in name, text in content, age in days), destination supporting `{nam}`, `{thang}`. Only considers files directly inside the source folder; first matching rule wins. Opening a folder with matching files shows a "N files match a rule" button; clicking opens a list with checkboxes. | Auto-moving without asking (easy to lose track of files). |
| OPS-24 | "Suggest names from content" for selected files: file text (plain text, Office; images and PDFs via OCR) → chat model if enabled, otherwise date plus first meaningful line. Dialog allows editing each name; renames through the standard batch rename path. | Renaming directly without preview. |
| VIEW-22 | After scanning a folder in Space map, save sizes of subfolders ≥ 10 MB, keeping 8 snapshots at least 1 day apart. "What just grew?" compares this scan against older snapshots and lists the biggest increases. | Periodic background scanning (disk overhead). |
| FIND-10 | Similar pictures: 64-bit dHash in a helper process, grouped when differing by ≤ 6 bits; suggests keeping the highest-pixel image. Selected discards go to the Recycle Bin. | Image recognition model (requires downloading a model). |
| OPS-25 | Remember move destinations by file extension (`moves.json`). Context menu includes "Move to …" for the top 3 folders (frequent and recent). | Predicting with a model. |
| FIND-11 | Group files in the same folder with the same extension whose names differ only by version suffix (`v2`, `final`, `(1)`, `bản sao`, date). Mark the newest version, diff text line by line, move older versions to the Recycle Bin. | Comparing content of every file pair (slow, error-prone). |
| PREV-19 | Read the `Zone.Identifier` stream written by browsers: details pane shows the download site and finds files from the same site; OPS-23 rules gain a "Downloaded from site" condition. | Storing a separate download history (only covers downloads made while the app is running). |

## Out of scope

- Moving, renaming, or deleting automatically without user confirmation.
- Sending file contents or file names off the machine.
- Reading PDF text past the first page: the first page is enough to identify the document.
- Indexing network drives: slow reads and drives can disconnect at any time.
