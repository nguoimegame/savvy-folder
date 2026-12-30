# Smart File Explorer: design

Date: 2026-12-25. Status: **approved**, section 8 added per new requirements (themes, viewer extensions, AI).
Interactive mockup: https://claude.ai/artifact/X6nc6jzngHqrrNthCbKMwY

Items marked *(proposed)* were chosen by Claude and have not been confirmed yet.

## 1. Purpose

A Windows 11 file explorer that handles everyday File Explorer tasks, adds smart features, and delivers a noticeably better UI.

**Your decisions:** full File Explorer feature set, smart features, Tauri (Rust + React), priority on improving the UI.

**Still unclear:** what annoys you most about File Explorer. This doc assumes slow file search, hidden commands, and a cluttered Downloads folder *(proposed)*.

## 2. Scope

**Goals**
- Replace the File Explorer window for everyday use.
- Find files when you only remember the content, not the name.
- Clean up messy folders without fear of losing files.

**Non-goals** *(proposed)*
- Replacing the Windows desktop, taskbar, or Open/Save dialogs.
- Custom cloud sync, or macOS/Linux builds.
- An AI chat panel. Smart features live directly in the search box, details pane, and cleanup view.

**Failure criteria**
- The app moves, renames, or deletes files without user approval.
- File contents leave the machine without the user enabling it.
- Browsing files is noticeably slower than File Explorer.

## 3. Approaches considered

| Approach | Pros | Cons |
|---|---|---|
| **Tauri (Rust + React), chosen** | Fastest and most flexible UI development | Native context menu and drag-and-drop take extra work; extra RAM for WebView2 |
| C# + WinUI 3 | Most native to Windows | Slower UI customization |
| C# + WPF | Stable, mature | Must build Win 11 styling from scratch |

## 4. UI

### Differences from File Explorer

| File Explorer | This app |
|---|---|
| Separate address bar and search box | One unified bar: paths, file search, natural-language queries, and commands (Ctrl K) |
| Row of unlabeled icons, always shown even when unavailable | Labeled commands that adapt to the current selection |
| Two-level context menu, "Show more options" | Single level with keyboard shortcuts; third-party app commands grouped at the bottom |
| Size column left blank for folders | Shows folder sizes with comparison bars |
| Separate file copy dialog | Progress in the status bar, with Pause |
| Hard-to-find Undo | Undo button appears right after every operation |

### Layout
Top to bottom: tabs, address bar, three columns (locations 216 px, list, details 304 px), and status bar at the bottom. Windows narrower than 1080 px hide the details pane; narrower than 760 px also hide the sidebar and secondary columns.

### Four mockup screens
1. **File browsing:** sortable table, multi-select, inline rename, preview, summary, related files.
2. **Natural-language search:** the app shows how it parsed the query as removable filters. Each result includes a snippet explaining why it matched.
3. **Review cleanup suggestions:** each row shows source and target with a checkbox. Nothing changes until you click Apply.
4. **Dual pane, dark mode:** includes a "Copy to right pane" command.

### Visual style *(proposed)*
- Cool neutral background. Dark green is reserved for selected items, primary buttons, and progress. Yellow is reserved for folders.
- Segoe UI Variable font at 13 px. Row height 37 px, with a spacious 46 px mode.
- Light or dark following Windows, with manual override.
- Motion only indicates state changes, around 150 ms, disabled when Windows reduces motion.
- Full keyboard accessibility, minimum 4.5:1 text contrast.

### Required states
Loading (streamed in batches), empty folder, no results, access denied, disconnected drive, name collision on copy, file in use by another app, indexing in progress. The mockup currently covers two states: empty folder and no results.

## 5. Technical design *(proposed)*

**Rust owns the data, React only renders.** Rust reads, sorts, filters, and holds the full listing. React requests only the visible slice and renders those rows.

| Component | Approach |
|---|---|
| Directory reading | Streamed in batches; watched for changes via `ReadDirectoryChangesW` |
| Copy, move, rename, delete | Windows `IFileOperation`; delete always sends to Recycle Bin |
| Undo | Dedicated operation log in SQLite |
| Context menu | Third-party commands loaded via `IContextMenu` in a helper process so faulty extensions cannot crash the app |
| Drag and drop with other apps | OLE drag and drop, implemented in Rust |
| Thumbnails | Windows cache; cancel requests once scrolled past |
| Folder sizes | Computed in the background, cached, shown when ready |
| Name and content search | SQLite FTS5 |
| Semantic search | Local multilingual embedding model via ONNX Runtime |
| Text in images | Built-in Windows OCR |
| Query parsing | Rules for dates and file types; embeddings for the rest |
| Summarization | Small local model; hidden on low-spec machines |

**Third-party commands in the context menu:** some extensions only work properly in the native Windows menu. For those, the app opens the native menu instead of re-rendering it.

**Privacy:** only index user-selected folders, defaulting to Downloads, Documents, Desktop, and Pictures. Cloud AI is not in the first version.

### Performance targets

| Task | Target |
|---|---|
| First row visible, cached folder | under 100 ms |
| Scrolling 100,000 files | around 60 fps |
| Idle RAM, excluding AI models | under 300 MB |

Measured on your machine: reading a 25,085-item folder took 2,059 ms on the first run and around 45 ms on subsequent runs. This was measured with .NET, not yet with the Tauri app.

## 6. Implementation order

This is split into smaller projects; each phase has its own plan and is usable as soon as it finishes.

1. **Risk validation:** 100,000-file listing, context menu with third-party commands (tested with TortoiseGit since 7-Zip is not installed on this machine), drag-and-drop to other apps. This phase also builds the foundation for themes, viewer extensions, and AI. If it fails, revisit the Tauri choice before continuing.
2. **File browsing:** screens 1 and 4, full file operations, undo, preview. No AI yet.
3. **Search:** name, content, then semantic search. Screen 2.
4. **Cleanup and summarization:** screen 3, summaries, related files.

Deferred *(proposed)*: advanced network drives, OneDrive status, tagging, pattern-based batch rename, setting as default file explorer. These are needed before claiming full parity with File Explorer.

## 7. Left to implementer

State management and virtual list libraries in React, Rust module layout, specific embedding model (chosen after benchmarking with Vietnamese), and message format between Rust and React.

## 8. Extensible architecture (added 2026-12-25)

**Your requirements:** optimal architecture, switchable themes, viewer extensions for additional file formats, and easy AI integration and usage. The approach below is *(proposed)*.

**Principle:** one code path per operation. The UI, Ctrl K command bar, and AI all call the same action registry in Rust, so adding an action makes it available to all three.

| Component | Approach |
|---|---|
| Core | Rust crate with no Tauri dependency, testable standalone |
| Themes | A single JSON file of 18 colors, no CSS. Drop it in the folder to use; invalid files keep the current theme active |
| Viewer extensions | A folder containing `manifest.json` and an HTML page. Runs in a sandboxed iframe: no network, no access to app commands, can only read the currently open file |
| Built-in viewers | Text and image viewers, built using the exact same extension format |
| AI controlling the app | `sfe mcp`: MCP server exposing tools from the action registry |
| AI authoring extensions & themes | Concise docs, JSON Schema, and `sfe ext check`, `sfe theme check` commands with clear errors so AI can self-correct |

**AI and privacy:** external AI may run in the cloud, so access is **off** by default. Users enable it themselves and choose individual folders. In phase 1, AI is read-only. From phase 2 onward, AI can only *propose* changes; proposals appear in the cleanup view and require the user to click Apply.

**Considered for extensions:** loading DLLs (fast, but bugs crash the app and code can read any file), WASM (safe, but hard to write and still requires custom rendering), sandboxed iframe (chosen: safe, and anyone who knows HTML or uses AI can write one).
