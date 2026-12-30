# Space map: design doc

2026-12-25. Addendum to `2026-12-25-smart-file-explorer-design.md` and `2026-12-25-browse-ui-design.md`.
Reference: SpaceSniffer, https://www.uderzo.it/main_products/space_sniffer/

**Your choice:** the space map is a second view mode for the current folder, and **only scans when switching to this view**. Items marked *(proposed)* were chosen by Claude.

## Purpose
See at a glance what is taking up disk space *(proposed, inferred from the "like SpaceSniffer" requirement)*. Each folder or file is a tile; the larger the tile, the more space it uses.

## Non-goals
- Color tagging, report export, NTFS alternate data streams, drag and drop from the space map, separate window, multi-tile selection, disk space tools for AI.
- The app does not delete or modify files itself. Deletion goes through the Windows context menu.

**Failure condition:** opening the app or browsing in List view becomes slower because of the space map.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **Second view mode, scan on switch (chosen)** | Shares address path and details pane; zero overhead in List view | First time opening Space map requires waiting for the scan |
| Second view mode, pre-scan in background | Instant when opening Space map | Uses disk and RAM even when unused |
| Separate window like SpaceSniffer | Can view side by side | Requires separate navigation |

## When scanning happens
| Event | App behavior |
|---|---|
| Open app, browse in List view | No scanning, no watching. App always opens in List view, does not remember previous view mode *(proposed)* |
| Click **Space map** | Scan the current folder and all levels below it |
| Enter a subfolder inside the scanned area | Reuse existing results, do not rescan |
| Go outside the scanned area (including up to parent) | Stop the old scan, scan the new folder |
| Click **Stop** | Keep partial results, show "Stopped" |
| F5 | Rescan from scratch |
| Return to **List** | Stop scanning and watching immediately. Completed scan results are kept for 5 minutes before freeing RAM; partial scans are discarded *(proposed)* |
| Return to Space map within 5 minutes | Show previous results with "Scanned at 10:32, press F5 to rescan" |

Scan threads run at low priority, using half the CPU cores, up to 8 threads.

## UI
```
[←][→][↑]  D: › WorkSpace     [List | Space map]  [*.mp4;>100mb]
Scanning… 182 GB, 120,400 files   [Stop]          Depth [−] 3 [+]
┌ Video 96 GB ─────────┬ node_modules 41 GB ┐
│ phim.mkv │ quay.mp4  │                    │
│          ├───────────┼ Pictures 22 GB ────┤
└──────────┴───────────┴────────────────────┘
```
- **Mouse:** click to select, double-click to enter folder or open file, right-click for Windows context menu. Hover shows name and size.
- **Keyboard:** arrow keys move to adjacent tile, Enter opens, `+` `-` change depth, Esc clears selection. Back, Up, Ctrl L, Ctrl F work as in List view.
- **Depth:** default 3, range 1 to 8.
- **Tiny tiles** are grouped into a single "N small items" tile within each folder.
- **Colors** by file type, taken from the active theme.
- **Details pane:** name, type, size, file count, date modified. First version has no content preview in Space map *(proposed)*.
- **Show hidden files** does not apply: hidden files still take up space so they are always counted, and this toggle is disabled.

## Filtering
Shares the filter input. In Space map, it accepts SpaceSniffer-style syntax, separated by `;`:

| Syntax | Meaning |
|---|---|
| `*.jpg;*.png` | File matches one of the patterns |
| `bao cao` | Name contains this text, accent-insensitive |
| `\|*.jpg` | Exclude these files |
| `>1mb` `<500kb` | Size (b, kb, mb, gb, tb; 1 kb = 1024 bytes) |
| `>2years` `<3months` | Last modified more than / less than ago (days, weeks, months, years) |

Name patterns combine with OR; all other conditions must match. Invalid syntax shows an error and keeps the current map displayed. Filtering does not rescan.

## Live updates on file changes
Active only while in Space map. Debounces changes every 500 ms, re-reads only the modified folder, resizes tiles with a brief flash (no flash when Windows animations are disabled). If changes arrive too fast or the drive is unsupported, show "May be outdated, press F5 to rescan".

## How sizes are counted
- Size is logical file length. NTFS compressed or sparse files may occupy less space on disk.
- Cloud-only files count as 0 and are not downloaded. OneDrive folders are still traversed.
- Junctions and symlinks are not followed.
- Hard-linked files (most common in `C:\Windows\WinSxS`) are counted multiple times, so the C: drive total may exceed actual disk usage.
- Unreadable folders show a hatched tile, with the total count shown in the status bar.
- At a drive root, when unfiltered, a "Free space" tile is shown.

## Architecture
Rust holds the entire tree and computes tile layout; React receives only visible tiles (up to 4,000) and draws them on a single canvas. No new dependencies.

## Targets
| Metric | Target |
|---|---|
| List view | Unchanged: first row under 100 ms, scroll p95 at most 20 ms |
| First tile after clicking Space map, cached folder | under 500 ms |
| Recompute layout for a 100,000-file tree | under 50 ms |
| Idle RAM 5 minutes after leaving Space map | under 300 MB |

Full-drive scan speed is not yet measured; will be measured in the final step.

## Left to the implementer
In-memory tree structure, work distribution across threads, canvas rendering details.
