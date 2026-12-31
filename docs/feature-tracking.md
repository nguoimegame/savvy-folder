# Tracking missing features compared to File Explorer

Created on 2026-12-28 by reading the code on `main` (`9ff3bb2`) and comparing against Windows 11 File Explorer. The app was not run to test each item.

**How to use**
- `[ ]` not started, `[x]` completed and merged into `main`.
- While in progress, keep `[ ]` and append at the end of the line: `(in progress: branch name)`. When done, add the PR link.
- If decided not to implement, move to the "Won't do" section with a reason.
- ⭐ marks higher-priority items *(suggested)*.
- IDs (`NAV-1`...) never change and are never reused, so they can be referenced in specs, commits, and PRs.

## Implementation order *(suggested)*

| Batch | Scope | IDs |
|---|---|---|
| 1 | Auto-refresh, drag and drop | VIEW-1, OPS-1, OPS-2, OPS-3 |
| 2 | Tabs, pin folders | NAV-1, NAV-2, NAV-3 |
| 3 | Thumbnails, Icons view | VIEW-2, VIEW-4 |
| 4 | Quick file selection, permanent delete, batch rename | SEL-1, SEL-2, OPS-4, OPS-6 |

## 1. Windows and navigation
- [x] **NAV-1** ⭐ Tabs (Ctrl T, Ctrl W) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-2** Open folder in new tab or new window (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-3** ⭐ Pin folders to sidebar (Quick access) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-4** Home page: recent files, favorites (https://github.com/nguoimegame/smart-file-explorer/pull/6)
- [x] **NAV-5** Expandable folder tree in sidebar (https://github.com/nguoimegame/smart-file-explorer/pull/6)
- [x] **NAV-6** Add to sidebar: Music, Videos, Recycle Bin, Network, OneDrive, Linux (WSL) (removed This PC) (https://github.com/nguoimegame/smart-file-explorer/pull/6, https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **NAV-7** Remember folders and tabs from last session (currently always opens Downloads) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-8** Address bar: autocomplete suggestions and history (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-9** Address bar: subfolder menu on `›` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-10** Address bar: support `%APPDATA%`, `shell:` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-11** Mouse Back/Forward buttons (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-12** Back button history list (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-13** Open folder shortcuts (`.lnk`) directly in the app (https://github.com/nguoimegame/smart-file-explorer/pull/5)

## 2. List display
- [x] **VIEW-1** ⭐ Auto-refresh List when another app changes files (currently requires pressing F5) (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-2** ⭐ Image, video, and PDF thumbnails (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-3** Real icons for files and programs (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-4** Icons view in multiple sizes (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-5** List, Tiles, Content, and Compact views (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-6** Group by date, type, etc. (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-7** Sort by Type (currently only Name, Date modified, Size) (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-8** Choose, resize, and reorder columns (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-9** Additional columns: date created, authors, image dimensions, etc. (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-10** Remember view mode per folder (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-11** Options to hide file extensions and show system files (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-12** Per-row OneDrive status (https://github.com/nguoimegame/smart-file-explorer/pull/8)

## 3. File selection
- [x] **SEL-1** Marquee drag selection (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-2** Type-ahead to jump to a file (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-3** Invert selection (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-4** Per-row checkboxes (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-5** Ctrl + arrow keys, Ctrl + Space (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-6** Total size of selected items (https://github.com/nguoimegame/smart-file-explorer/pull/11)

## 4. File operations
- [x] **OPS-1** ⭐ Drop files from other apps into the app (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-2** ⭐ Drag and drop between folders inside the app (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-3** Drag out to other apps: allow moving, and test with a real mouse (code exists, copy only, untested) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-4** Permanent delete (Shift Delete) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-5** Redo (Ctrl Y) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-6** Batch rename (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-7** Tab to move to renaming the next file (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-8** Full "New" menu: Word, Excel, shortcut, etc. (currently only folder and text file) (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-9** Dim cut items (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-10** Ctrl Shift C to copy path, Alt Enter to open Properties (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-11** Paste and rename in Space map (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-12** Paste in search results (https://github.com/nguoimegame/smart-file-explorer/pull/13)

## 5. Built-in Windows commands
Compress, extract, share, Open with, and Send to may already appear under "Other apps" or "Show more options".

- [x] **WIN-1** Dedicated buttons for Compress and Extract (https://github.com/nguoimegame/smart-file-explorer/pull/14)
- [x] **WIN-2** Dedicated buttons for Share, Open with, and Send to (https://github.com/nguoimegame/smart-file-explorer/pull/15)
- [x] **WIN-3** Browse inside ZIP files like folders (https://github.com/nguoimegame/smart-file-explorer/pull/14)
- [x] **WIN-4** Empty and restore Recycle Bin (in addition to Undo) (https://github.com/nguoimegame/smart-file-explorer/pull/16)
- [x] **WIN-5** Sidebar context menu: eject USB, format, rename drive (https://github.com/nguoimegame/smart-file-explorer/pull/15)
- [x] **WIN-6** Windows and third-party app commands when right-clicking empty space (https://github.com/nguoimegame/smart-file-explorer/pull/15)

## 6. Search
- [x] **FIND-1** Search inside file contents (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-2** Search across the entire PC at once (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-3** Filter by properties: author, date taken, tags (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-4** Saved searches and search history (https://github.com/nguoimegame/smart-file-explorer/pull/17)

## 7. Preview and details
- [x] **PREV-1** PDF preview (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-2** Office preview (https://github.com/nguoimegame/smart-file-explorer/pull/18; text only)
- [x] **PREV-3** Video and audio preview (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-4** Edit properties, tags, and ratings (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-5** Toggle and resize the details pane (https://github.com/nguoimegame/smart-file-explorer/pull/18)

## 8. Networking and system integration
- [x] **SYS-1** Browse network computers, map network drives (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-2** FTP (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-3** Phones and cameras (MTP) (implemented in https://github.com/nguoimegame/smart-file-explorer/pull/19, removed along with This PC; rebuilt in the sidebar: https://github.com/nguoimegame/savvy-folder/pull/55, not yet tested with a real device)
- [x] **SYS-4** Show network drive capacity (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-5** Set as default file explorer, Win E (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-6** Installer (`bundle.active` is currently `false`) (https://github.com/nguoimegame/smart-file-explorer/pull/19; via zip and `scripts/package.ps1`, `bundle.active` remains off)

## Second review (2026-12-28)

Re-checked on `main` (`0425b46`) by reading the code. Not manually cross-checked against a running File Explorer.

### ZIP files and archives
- [x] **WIN-7** ⭐ Copy, cut, paste, and drag files out of a ZIP (currently only has an Extract button) ([#24](https://github.com/nguoimegame/smart-file-explorer/pull/24)) (https://github.com/nguoimegame/savvy-folder/pull/51)
- [x] **WIN-8** Open password-protected ZIPs ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [x] **WIN-9** Extract RAR, 7z, TAR; ZIPs with compression other than Deflate ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27); password-protected RAR and 7z not yet supported)
- [x] **WIN-10** Progress bar and Cancel button when compressing or extracting ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [x] **WIN-11** Drop or paste files into a ZIP ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))

### Operations and navigation
- [x] **OPS-13** ⭐ Enter opens all selected items (currently only opens when exactly one is selected) ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **OPS-14** Right-click drag to choose copy, move, or create shortcut ([#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))
- [x] **NAV-14** ⭐ Context menu in Recycle Bin, This PC, Network, and Windows Search results ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **NAV-15** Keyboard selection and opening on those pages ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **NAV-16** Drag to reorder tabs, drag a tab out into a new window ([#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [x] **NAV-17** Drag folders to the sidebar to pin, drag to reorder pinned items ([#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [x] **NAV-18** F4 (address bar) and F11 (full screen) keys ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **NAV-19** Sidebar detects newly plugged-in USB drives without leaving and returning to the window ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **NAV-20** Gallery and Libraries pages ([#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))

### Display
- [x] **VIEW-13** Ctrl + mouse wheel to change icon size and view mode ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **VIEW-14** Sort by any column (currently only Name, Date modified, Date created, Type, Size) ([#29](https://github.com/nguoimegame/smart-file-explorer/pull/29))
- [x] **VIEW-20** App does not freeze when opening an offline network drive or rendering many thumbnails; faster opening of large ZIPs and sorting by image dimensions or authors ([#41](https://github.com/nguoimegame/smart-file-explorer/pull/41))

## Third review (2026-12-28): compared to other file explorers

Compared against Files, File Pilot, OneCommander, XYplorer, Directory Opus, Total Commander, and the 2026 version of File Explorer. This app's status is based solely on reading `main` (`91d1057`) without running it. Other apps' features are taken from their product pages. Batch order is *(suggested)*.

### Batch 1: do first
- [x] **NAV-21** ⭐ Dual pane side by side, with copy/move commands to the other pane (Files, OneCommander, XYplorer, Opus; screen 4 of the [original design](superpowers/specs/2026-12-25-smart-file-explorer-design.md)) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **PREV-6** ⭐ Quick Look with Space (OneCommander) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **VIEW-15** ⭐ Folder sizes inline in the list with comparison bars (Files, XYplorer; in the original design) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **NAV-22** ⭐ Command palette: type a name to run a command (Files, File Pilot; Ctrl K is currently search subfolders, so another shortcut is needed) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **OPS-15** ⭐ Advanced batch rename: find/replace, regex, sequence numbers, dates, preview (XYplorer, OneCommander, Total Commander; currently only outputs `name (1)`, `name (2)`) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **NAV-23** ⭐ Reopen closed tab, Ctrl Shift T (Files) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **WIN-12** ⭐ Dedicated button for Open in Terminal (may already appear in the Windows menu) (https://github.com/nguoimegame/smart-file-explorer/pull/32)

### Batch 2: smart features from the original design
- [x] **FIND-5** Natural-language search, showing each understood filter with the ability to remove it (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **FIND-6** Semantic search with a local model (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **FIND-7** Search text in images using Windows OCR (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **OPS-16** Cleanup suggestions: review line by line, apply changes only when clicking Apply (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **PREV-7** Local file summarization and related-file suggestions (https://github.com/nguoimegame/smart-file-explorer/pull/33)

### Batch 3: cleanup and organization
- [x] **FIND-8** Find duplicate files (XYplorer, Opus, Total Commander) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-17** Compare and sync two folders (Opus, Total Commander; after NAV-21) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **VIEW-16** Color labels and filtering by label (Files, XYplorer, Opus; currently only text tags can be edited) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **VIEW-17** Flat view: combine files from all subfolders into a single list (XYplorer, File Pilot) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-18** Shelf: collect files from multiple locations and copy them at once (XYplorer's Paper Folders) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-19** Show which app is locking a file when it cannot be deleted or moved (2026 version of File Explorer) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **PREV-8** MD5 and SHA-256 checksums (Files; XYplorer supports hash verification) (https://github.com/nguoimegame/smart-file-explorer/pull/34)

### Batch 4: power users
- [x] **SYS-7** Custom keyboard shortcuts (Files, File Pilot, XYplorer, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **SYS-8** Custom commands and scripts (OneCommander, XYplorer, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **OPS-20** Copy queue (XYplorer, Opus); progress in the status bar with Pause (original design) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **VIEW-18** Git status: modified files, current branch (Files) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **OPS-21** Batch image format conversion and resizing (OneCommander, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **VIEW-19** Finder-style nested column view (OneCommander) (https://github.com/nguoimegame/smart-file-explorer/pull/35)

### Not recommended yet *(suggested)*
- [x] **SYS-9** SFTP and dedicated cloud drives: high effort, OneDrive is already available (https://github.com/nguoimegame/savvy-folder/pull/56)
- [x] **SYS-10** Larger plugin system: viewer extensions and MCP already exist (https://github.com/nguoimegame/savvy-folder/pull/57)

## Before open-sourcing
- [x] **SYS-11** Rename app to SavvyFolder (https://github.com/nguoimegame/savvy-folder/pull/46)

## Additional requests
- [x] **WIN-13** Free up drive space like Windows Disk Cleanup (https://github.com/nguoimegame/savvy-folder/pull/48)
- [x] **SYS-12** Landing page on GitHub Pages (https://github.com/nguoimegame/savvy-folder/pull/50)
- [x] **OPS-22** Upload files to FTP from inside the app (https://github.com/nguoimegame/savvy-folder/pull/52)
- [x] **WIN-14** Extract password-protected RAR and 7z archives (https://github.com/nguoimegame/savvy-folder/pull/53)
- [x] **VIEW-21** Keep color labels attached to files when renamed outside the app (https://github.com/nguoimegame/savvy-folder/pull/54)
- [x] **SYS-13** English UI (https://github.com/nguoimegame/savvy-folder/pull/58)
- [x] **SYS-14** Add 10 built-in themes, including four seasons; each theme has its own vector art (https://github.com/nguoimegame/savvy-folder/pull/60)
- [x] **SYS-16** Double-click `.exe` installer, uninstallable from Windows Settings ([design](superpowers/specs/2026-12-29-trinh-cai-exe-design.md)) ([PR 81](https://github.com/nguoimegame/savvy-folder/pull/81))
- [x] **SYS-15** UI localized in all Windows 11 languages ([design](superpowers/specs/2026-12-29-da-ngon-ngu-design.md)) ([PR 79](https://github.com/nguoimegame/savvy-folder/pull/79))
- [x] **SYS-17** Landing page: installer download button, live preview of all 12 themes ([design](superpowers/specs/2026-12-29-trang-gioi-thieu-theme-design.md)) ([PR 83](https://github.com/nguoimegame/savvy-folder/pull/83))
- [x] **SYS-18** Landing page in 12 languages ([design](superpowers/specs/2026-12-29-trang-gioi-thieu-da-ngon-ngu-design.md)) ([PR 84](https://github.com/nguoimegame/savvy-folder/pull/84))
- [x] **SYS-19** Open-source readiness: English README, contributing guide, security policy, issue and PR templates, bundled library licenses ([PR 86](https://github.com/nguoimegame/savvy-folder/pull/86))
- [x] **SYS-20** Installer notifies when WebView2 is missing and opens Microsoft's download link ([design](superpowers/specs/2026-12-29-trinh-cai-exe-design.md)) ([PR 100](https://github.com/nguoimegame/savvy-folder/pull/100))
- [x] **SYS-21** Update notifications, off by default ([design](superpowers/specs/2026-12-30-bao-ban-moi-design.md)) ([PR 101](https://github.com/nguoimegame/savvy-folder/pull/101))
- [x] **SYS-22** Installer built on GitHub with provenance attestation; ready for winget and code signing ([how-to](releasing.md)) ([PR 102](https://github.com/nguoimegame/savvy-folder/pull/102))
- [x] **SYS-23** Update from inside the app: download, verify, install, reopen ([design](superpowers/specs/2026-12-30-tu-cap-nhat-design.md)) ([PR 109](https://github.com/nguoimegame/savvy-folder/pull/109))
- [x] **SYS-26** Landing page leads with the tools File Explorer lacks: comparison table, batch rename demo, quick look and duplicate finder screenshots ([design](superpowers/specs/2026-12-30-trang-gioi-thieu-khac-biet-design.md)) ([PR 113](https://github.com/nguoimegame/savvy-folder/pull/113))
- [x] **SYS-28** 40-second intro video on the landing page and in the README ([PR 124](https://github.com/nguoimegame/savvy-folder/pull/124))
- [x] **PREV-9** Source code viewer: syntax highlighting, line numbers (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-10** Formatted Markdown viewer (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-11** Table CSV viewer with column sorting (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-12** Font viewer reporting missing Vietnamese characters (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-13** Tree JSON viewer ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-14** HEIC, TIFF, and Photoshop image viewer ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-15** EPUB ebook viewer ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-16** 3D model viewer: STL, OBJ, GLB ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-17** SQLite database viewer ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-18** EML email viewer ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))

## Smart features, batch 2
[Design](superpowers/specs/2026-12-29-tu-sap-xep-design.md)

- [x] **FIND-9** Background index for image OCR and semantic search ([PR 66](https://github.com/nguoimegame/savvy-folder/pull/66))
- [x] **OPS-23** Auto-sorting folder rules ([PR 67](https://github.com/nguoimegame/savvy-folder/pull/67))
- [x] **OPS-24** Suggest file names from content ([PR 68](https://github.com/nguoimegame/savvy-folder/pull/68))
- [x] **VIEW-22** Which folders just grew ([PR 69](https://github.com/nguoimegame/savvy-folder/pull/69))
- [x] **FIND-10** Find similar pictures ([PR 70](https://github.com/nguoimegame/savvy-folder/pull/70))
- [x] **OPS-25** Suggest move destinations ([PR 71](https://github.com/nguoimegame/savvy-folder/pull/71))
- [x] **FIND-11** Detect versions of the same document ([PR 72](https://github.com/nguoimegame/savvy-folder/pull/72))
- [x] **PREV-19** Where this file was downloaded from ([PR 73](https://github.com/nguoimegame/savvy-folder/pull/73))

## Smart features, batch 3
[Design](superpowers/specs/2026-12-29-thoi-quen-va-tong-ket-design.md)

- [x] **OPS-26** Suggest rules from file-moving habits ([PR #75](https://github.com/nguoimegame/savvy-folder/pull/75))
- [x] **OPS-27** Folder roundup: installers, duplicate files, old versions, unused files ([PR #76](https://github.com/nguoimegame/savvy-folder/pull/76))

## Cloud websites
[Design](superpowers/specs/2026-12-30-web-drives-design.md)

- [x] **SYS-24** Google Drive and OneDrive websites inside the main pane ([PR 110](https://github.com/nguoimegame/savvy-folder/pull/110), [PR 111](https://github.com/nguoimegame/savvy-folder/pull/111))
- [x] **SYS-25** Dropbox, MEGA and TeraBox websites inside the main pane ([PR 112](https://github.com/nguoimegame/savvy-folder/pull/112))

## Comparing
[Design](superpowers/specs/2026-12-30-extension-so-sanh-design.md)

- [x] **OPS-28** Compare two files or two folders side by side, as an extension ([PR 114](https://github.com/nguoimegame/savvy-folder/pull/114))

## Cleanup and performance
[Design](superpowers/specs/2026-12-30-don-dep-va-hieu-nang-design.md)

- [x] **WIN-15** Clear Chrome, Edge and Firefox caches in Free up space ([#115](https://github.com/nguoimegame/savvy-folder/pull/115))
- [x] **VIEW-23** Size by file type in Space map ([#115](https://github.com/nguoimegame/savvy-folder/pull/115))
- [x] **WIN-16** Uninstall apps, largest first ([#115](https://github.com/nguoimegame/savvy-folder/pull/115))
- [x] **FIND-12** Find blurry or dark pictures ([#115](https://github.com/nguoimegame/savvy-folder/pull/115))
- [x] **SYS-27** Performance: sleeping background apps, startup apps ([#115](https://github.com/nguoimegame/savvy-folder/pull/115))

## Home page
[Design](superpowers/specs/2026-12-31-home-moi-design.md)

- [x] **NAV-24** Drives with free space on Home; folder and drive commands on right-click ([PR 118](https://github.com/nguoimegame/savvy-folder/pull/118))
- [x] **NAV-25** Recent folders on Home ([PR 118](https://github.com/nguoimegame/savvy-folder/pull/118))
- [x] **NAV-26** Recent files grouped by day, with thumbnails and a type filter; remove from Recent ([PR 118](https://github.com/nguoimegame/savvy-folder/pull/118))
- [x] **NAV-27** Filter box, cleanup tools and collapsible sections on Home ([PR 118](https://github.com/nguoimegame/savvy-folder/pull/118))

## Icons

- [x] **VIEW-24** An icon for every menu command, and a different one for each Settings page ([PR 119](https://github.com/nguoimegame/savvy-folder/pull/119))

## Won't do
- Replacing Windows Open/Save dialogs, desktop, or taskbar: excluded in the [original design](superpowers/specs/2026-12-25-smart-file-explorer-design.md), section 2.
