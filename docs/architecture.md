# Architecture

Updated 2026-12-28, after a full codebase review and cleanup.

## Parts and dependency direction

```
ui (React) ──IPC──> src-tauri (app) ──> crates/shell ──> crates/core
                          │                                  ▲
                          └──────────────────────────────────┤
                                       crates/cli (sfe, MCP) ┘
crates/shell runs in two places: as a library in the app, and as sfe-shell-host.exe (helper process)
```

| Part | Holds | Must not |
|---|---|---|
| `crates/core` | Rules and data: listing, search, space map, operation journal, settings | Know about Tauri, the UI, or Shell COM |
| `crates/shell` | Everything with Windows Shell, COM, OCR, image decoding | Hold app state |
| `src-tauri` | Maps `session` + `id` to paths, calls core and shell | Contain rules that belong in core |
| `ui` | Rendering, keyboard, mouse | Assemble paths itself to run commands on selected items |

Three rules keep the app fast and safe:

1. Rust holds the data. The UI only requests pages of rows and sends back `id`.
2. Third-party Windows extensions run in `sfe-shell-host.exe`. If one hangs or crashes, the app stays alive.
3. Every file change goes through `FileOp` and the journal, so Recycle Bin and Ctrl Z work.

## Patterns in use

| Pattern | Where | Purpose |
|---|---|---|
| Command + Memento | `core/fileop`: `FileOp`, `Done`, `Journal` | Undo, redo |
| Registry + Strategy | `core/action.rs`, `core/actions/` | Adding an AI tool means adding an `Action` |
| Out-of-process proxy | `ShellHost`, `ThumbHost`, `shell/one_shot.rs` | Isolate Shell, restart on failure |
| Facade | `Sessions`, `Operator` (`src-tauri/fileops`), `useApp` (UI) | One entry point per group of tasks |
| Repository | `Sessions`, `Spaces` | Track open instances, look up by session ID |
| Observer | `Listing::watch`, `Search`, IPC channel | Push updates to the UI |
| Adapter | `Source` (`sessions.rs`), `PageSource` (`usePages`) | Folders and search results share one table |
| Dependency injection | `run` in `fileops/engine.rs`, `<App>`'s `ipc` | Tests need neither Windows Shell nor Tauri |
| Tables instead of branching | `KINDS`, `useDialogs`, `commands.ts` | Adding a new kind means adding one row |

## Where to edit when adding features

| To add | Edit |
|---|---|
| Command on selected items | Task-specific module in `src-tauri/src`, `ipc.ts`, `ui/src/app/useActions.ts`, `commands.ts` |
| Dialog | One row in `useDialogs.ts`, rendering in `Dialogs.tsx`, frame from `ops/Dialog.tsx` |
| Work needing Shell | `<task>.rs` and `<task>_host.rs` in `crates/shell`, using `stdio` and `one_shot` |
| File operation | A `FileOp` variant in core; `Operator` handles the journal |
| AI tool | An `Action` in `crates/core/src/actions` |

Step-by-step instructions are in the `add-app-command` skill.

## Results of the 2026-12-28 review

The overall structure was sound and kept intact. The issues were a few files doing too much and duplicated rules.

| Before | After |
|---|---|
| `App.tsx` 1577 lines, one component | 197 lines of layout; logic lives in `ui/src/app/` |
| `commands.rs` 1154 lines | 8 task-specific modules, plus `support.rs` |
| `fileops.rs` 1314 lines | `fileops/`: `engine` unaware of Tauri, one file per command group |
| 5 ways to invoke `sfe-shell-host` | One: `one_shot` + `stdio` |
| File attribute constants, path comparison keys, modified time, `lock` copied across modules | `attributes`, `path::key`, `clock`, `sync` in core |
| 5 dialogs building their own frame | `ops/Dialog.tsx` |
| `localStorage` read/write written 7 times | `lib/store.ts` |

TypeScript now reports errors on unused variables or parameters (`noUnusedLocals`, `noUnusedParameters`).

### Bugs fixed by consolidating rules

- The Pictures page could download OneDrive online-only files when rendering thumbnails. The "do not read cloud-only files" rule now lives in `ThumbHost`, enforced for every caller.
- Custom commands and "Open in Terminal" could run on the wrong folder when the name ended with a dot or space. The app now rejects them.
- Esc did not close four dialogs (clean up folder, duplicate files, compare folders, convert images) once focus left them. It now closes all dialogs.
- Password-protected archives opened from column view now prompt for a password instead of only showing an error.

### Intentionally left as is

| Place | Why |
|---|---|
| `useExplorer.ts` (about 450 lines) | Tabs, history, selection, and scroll position must update together. Splitting them would make the parts hold each other's state |
| Separate directory traversal loops (search, space map, duplicates, semantic) | They differ in limits, hidden files, and links. Merging them would require many flags |
| `search/natural.ts` | Long because it is a word and rule table, with its own tests |
| `Source` has several two-arm `match` expressions | There are only two source kinds; a trait would be longer |
