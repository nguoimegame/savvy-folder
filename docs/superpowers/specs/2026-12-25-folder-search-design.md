# Search files in the open folder: design

2026-12-25. Status: **approved**. Supplements `2026-12-25-smart-file-explorer-design.md`, `2026-12-25-browse-ui-design.md`, and `2026-12-25-space-map-design.md`.
Reference: Everything, https://www.voidtools.com/support/everything/

**You chose:** Everything-style search, scoped to whichever folder search is opened in, reading the folder when search opens (approach 1, no administrator privileges required). Items marked *(proposed)* were chosen by Claude.

## Purpose
Type a few characters to immediately see matching file names at any level under the open folder, without having to remember which subfolder a file is in *(proposed, inferred from requirements)*.

## Non-goals
- Whole-PC search, Windows service, reading the NTFS file table, persisting an index to disk.
- Searching file contents, semantic search, regex, grouping conditions with `< >`, saving queries.
- Changing how AI searches files: AI still searches only in the folders you have allowed.

**Considered a failure if**
- App startup or browsing in List view slows down because of search.
- A menu command runs on a different file than the one selected.
- Results are incomplete or stale without the app indicating it.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| **Read the folder when search opens (chosen)** | No administrator privileges needed; reuses the Space map scanner; works on network drives and USB drives | Very large folders take tens of seconds to return complete results |
| Read the NTFS file table and USN journal like Everything | Drive roots return full results faster | Requires administrator privileges; has to read the table for the entire drive even when searching one folder |

Measured on this machine with a test program, 8 threads, partially cached: Downloads 63,268 items in 1.8 seconds; `D:\WorkSpace` 1,963,484 items in 13.5 seconds.

## UI
```
[←][→][↑] D: › WorkSpace   [Search in WorkSpace: ke hoach ext:docx   ×]
Reading… 804,771 items, 12 results   [Stop]
Name                 Folder         Date modified  Type   Size
Kế hoạch 2026.docx   Docs\Quý 1     2026-12-20     Word        48 KB
```
- **Open:** Ctrl K or the **Search** button next to the filter box. The search box replaces the filter box. Ctrl F in List view still filters only items directly inside the folder; while searching, it focuses the search box.
- **Close:** Esc, the × button, or navigating to another folder. Pressing Esc while Settings is open closes Settings first.
- **Empty box:** no results shown yet, only a few syntax examples; the app keeps reading in the background.
- **Folder column** shows the location relative to the folder being searched. Click it, or press Ctrl Enter, to open the containing folder with the file pre-selected.
- **Open result:** Enter or double-click. Files open, folders navigate into. Pressing Back returns to the exact previous query, results, and scroll position.
- **Keyboard:** Down arrow moves from the search box to the first result; everything else matches List view. Enter in the search box opens nothing, because results may have just changed. When results change, the cursor follows the item it is on.
- **Details pane and preview** work the same as in List view. Below 760 px window width, the date and type columns hide while the Folder column stays.
- **Sort:** defaults to name, folders first; click a header to change, same as List view.
- **Hidden files:** follows the Show hidden files button. Items inside a hidden folder also count as hidden. When matching items are hidden, show "and N hidden items" with a Show button.
- **Clicking List or Space map** leaves search; Ctrl K in Space map searches the folder Space map is currently viewing.

### Menu and drag-and-drop with multiple items
The Windows context menu invocation currently assumes all selected items are in the same folder. With search results that no longer holds: two identically named files in different folders could cause Delete to run on the wrong file.
- Items in the same folder: menu works normally.
- Different folders: do not open the menu; show "Selected items are in different folders. Select items in the same folder to use the menu." The helper process that opens the menu must also reject this itself, not rely solely on the UI.
- Dragging to another app only copies. Must be tested with two identically named files in different folders; if it does not behave correctly, reject it the same way as the menu.

## Syntax
| Input | Meaning |
|---|---|
| `ke hoach` | Name contains both "ke" and "hoach". Case- and accent-insensitive |
| `"ke hoach"` | Contains this exact phrase |
| `.doc \| .pdf` | Either one |
| `!nhap` | Does not contain "nhap" |
| `*.jpg` `anh?.png` | Pattern, must match the full name |
| `docs\ke` | With `\`, matches against the path relative to the searched folder |
| `ext:docx;pdf` | File extension |
| `size:>10mb` `size:1mb..5mb` | Size (b, kb, mb, gb, tb; 1 kb = 1024 bytes). Folders never match |
| `dm:today` `dm:yesterday` `dm:7days` `dm:2026-12` `dm:>2026-01-15` | Modified date in local machine time; `7days` is the last 7 days |
| `file:` `folder:` | Files only, folders only |

- `|` binds its two adjacent conditions first, before spaces: `bao cao .doc | .pdf` means contains "bao", contains "cao", and has one of the two extensions *(proposed)*.
- `size:` and `dm:` accept `>`, `>=`, `<`, `<=`, and ranges `a..b`; `!` can precede any condition.
- Incomplete input (`size:`, `size:>`) ignores that condition without reporting an error. An unclosed quote runs to the end of the query. Invalid syntax (`size:abc`, `abc:1`, `size:5mb` missing a comparison operator) reports an error right below the box and keeps the current results.
- `dm:>7days` is older than 7 days, `dm:<7days` is within the last 7 days.
- The Space map filter box keeps its own SpaceSniffer-style syntax, as previously approved.

## When the disk is read
| When | What the app does |
|---|---|
| App opens, browsing in List view | Does not read, does not watch |
| Open search | Reads the open folder and all levels below it, streaming results in |
| Search in a subfolder of an already-read tree | Reuses it, showing only results inside that subfolder |
| Search elsewhere | Stops the previous read, reads the new folder |
| Click **Stop** | Keeps what has been read so far, shows "Stopped, results may be incomplete" |
| F5 | Re-reads from scratch, keeping the query |
| Leave search | Stops reading and stops watching. Completed data is kept for 5 minutes before freeing RAM; partial reads are discarded |
| Return within 5 minutes | Shows immediately, with "Read at 10:32, press F5 to refresh" |

While searching, the app watches the folder and automatically updates results, preserving selected items if they still exist. If changes arrive too fast or the drive is unsupported, it shows "May be outdated, press F5 to refresh".

Space map and search **share one tree**, with at most one tree in RAM at a time: opening Space map and then searching the same folder does not re-read.

### Edge cases
- Junctions and symlinks appear in results but are not traversed into.
- Online-only files are still searchable, show their real size, and are not downloaded.
- Unreadable folders: skipped, with the count shown in the status line.
- Ambiguous names (ending in a dot, matching a reserved device name): still searchable; context menu and opening reject them as before.
- Searched folder is deleted or drive is unplugged: show an error, keeping Retry and Up to parent folder buttons.

## Algorithm
Takes the core ideas of Everything, minus NTFS reading:
1. **Names stored contiguously in RAM.** Accent-stripped, lowercased names sit in one contiguous buffer, computed once during reading. Each search scans this buffer across multiple cores.
2. **Cheap conditions run first:** type, size, date, then name, and path last.
3. **Typing more characters refines previous results,** only when the new query is guaranteed narrower. Changing `!`, `|`, wildcards, or numeric conditions searches from scratch.
4. **Sort order is precomputed** once reading finishes, so a query matching millions of items does not re-sort. While still reading, only matching items are sorted.
5. **Do not store paths.** Each item only remembers its parent folder; paths are assembled when rendering a row or when the query contains `\`.
6. **Typing again cancels the previous search;** stale results must never overwrite newer results.

Rust holds all the data; React only requests the visible slice, reusing the List table. Reads with up to 8 threads. No new dependencies added.

This replaces "SQLite FTS5" for **name search** in the main design. Content search in phase 3 is unchanged.

## Targets
Measured on this machine, release build.

| Task | Target |
|---|---|
| List view | Unchanged: first row under 100 ms, scroll p95 at most 20 ms |
| First result when searching Downloads, query matching many items | under 300 ms |
| Full read of Downloads, `D:\WorkSpace` (cached) | under 3 seconds, under 20 seconds |
| Each name query change, 2 million items, read finished | under 50 ms |
| Same as above, query containing `\` | under 150 ms |
| Additional RAM for 2 million items | under 320 MB |
| Idle RAM 5 minutes after leaving search | under 300 MB |

The 200 MB figure I mentioned earlier was too low: recalculating based on the Space map tree structure plus accent-stripped names and sort order puts it around 250 to 320 MB. The root of drive D (over 2.8 million items) will need more. Cold read after reboot has not been measured yet.

### Measurements on 2026-12-25
| Task | Measured |
|---|---|
| List view, 100,000 files | First row 38 ms, scroll p95 18.4 ms |
| First result | Downloads 0.13 seconds; 100,000-file folder 216 to 269 ms |
| Full read of Downloads (63,268 items) | 1.0 seconds the first time, 0.5 seconds cached |
| Full read of `D:\WorkSpace` (2,121,564 items) | 22.8 seconds the first time, 14.0 seconds cached |
| Query change, 2 million items | 10 to 28 ms; query with `\` 45 ms |
| Keypress to visible results, 100,000 files | 16 ms |
| Additional RAM for 2 million items | 251 MB; total app 423 MB while searching `D:\WorkSpace` |
| Idle RAM 5 minutes after leaving search | 179 MB |

Tested in the real app: open file location, Back, F5, Stop, files added and deleted during search, hidden files, junctions, two identically named files in different folders (menu rejected), rapid switching between Space map and search, light and dark themes, narrow window. OneDrive: 14,290 online-only files remained online-only after searching.

Not yet tested: typing with a real Vietnamese IME, dragging two identically named files into File Explorer with a real mouse, cold read after reboot.

## Verification
- **Automated:** every syntax line and its errors; incremental filtering produces the same results as searching from scratch; events from a previous read do not appear; files added, deleted, renamed during search; hidden files; unusual names.
- **Safety:** select two identically named files in different folders; the menu must be rejected in both the UI and the helper process.
- **Performance:** add a 2-million-item benchmark, run separately like the 100,000-file benchmark.
- **In the real app:** search, open, open file location, Back, F5, Stop, context menu, and drag-and-drop.

## Implementation order
Start after the `feat/space-map` branch is finished and merged, since both touch the shared tree, scanner, top bar, and main view. At that point, the Space map tree needs to additionally track: hidden files, links, and online-only files. The numbers Space map shows must not change because of this.

## Left to the implementer
Name buffer layout, how work is split across threads, how search commands are merged with List commands, and how results are remembered for the Back button.
