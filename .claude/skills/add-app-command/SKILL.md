---
name: add-app-command
description: Use when adding or changing a feature in this repo that crosses Rust and React - a Tauri command, an Ipc method, a context-menu item, a shortcut, a file operation, or anything that calls the Windows Shell.
---

# Add a command to the app

Rust holds the data, React only renders. The UI sends `session` + `ids`; Rust resolves them to paths.

## Places to edit, in order

| # | File | Task |
|---|---|---|
| 1 | `crates/core/src/<module>.rs`, `crates/core/tests/<module>.rs` | Pure logic, no Tauri dependency, with tests |
| 2 | `src-tauri/src/<module>.rs` | `#[tauri::command]`, returns `Result<T, SfeError>` |
| 3 | `src-tauri/src/main.rs` | Add to `generate_handler!`; add `mod` for new modules, `.manage(...)` for new state |
| 4 | `ui/src/ipc.ts` | Add to **both**: `interface Ipc` and the object calling `invoke("ten_lenh", { ... })` |
| 5 | `ui/src/listing/fakeIpc.ts` | Fake implementation of the new method; without it `tsc` and UI tests break |
| 6 | `ui/src/app/` or area component | Logic in the matching hook (`useActions` for selected items); commands in `commands.ts`; shortcuts in `useShortcuts.ts`; dialogs add one row in `useDialogs.ts` and render in `Dialogs.tsx`. `App.tsx` is layout only |
| 7 | `ui/src/App.<khu-vuc>.test.tsx` | Test via `<App ipc={fakeIpc([...])} />` |

Optional additions by type:
- Context menu item: `ui/src/menu/commands.ts` (`ITEM_COMMANDS` or `BLANK_COMMANDS`), so it can be hidden in Settings.
- Shortcut: `ACTIONS` in `ui/src/nav/hotkeys.ts`.
- AI tool (`sfe mcp`): `crates/core/src/actions/`, tests in `crates/cli/tests/mcp.rs`, docs in `docs/extending/ai.md`. Read-only; paths checked via `caller.check`.

Parameters in `invoke` are camelCase (`maxSide`), and Rust receives snake_case (`max_side`). Returned structs need `#[serde(rename_all = "camelCase")]`.

## Template

```rust
#[tauri::command]
pub async fn convert_images(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, format: String) -> Result<String, SfeError> {
    let paths = sessions.shell_paths(session, &ids)?; // rejects ambiguous names and items inside ZIP
    blocking(move || work(&paths, &format)).await     // anything touching disk
}
```

`Sessions` is in `src-tauri/src/sessions.rs`; `blocking`, `on_shell`, `change_settings`, `host_exe` are in `support.rs`; `lock` is in `sfe_core::sync`. Put commands in task-specific modules (`rows`, `menus`, `preview`, `places`, `window`, `preferences`, `fileops/*`…), do not reopen a single shared `commands.rs` file.

## Pick the right tool

| Need | Use |
|---|---|
| Paths of selected items | `sessions.shell_paths`; use `real_paths` if copying or dragging items inside ZIP too |
| Current folder | `sessions.shell_dir` (rejects ambiguous names and paths inside ZIP) |
| Disk reads, waiting on processes | `blocking(...)`; disconnected network drives can hang for a long time |
| Calling Windows menus or dialogs | `on_shell(shell, move \|shell\| ...)` |
| Locking a `Mutex` | `lock(&m)`, not `unwrap()` |
| Creating, copying, moving, renaming, deleting files | `files.operator(&window).execute(vec![FileOp...], ...)` in `src-tauri/src/fileops/`, to get Recycle Bin and Ctrl Z |
| Shell, COM, OCR, image decoding | A mode of `sfe-shell-host`: on the app side `crates/shell/src/<task>_host.rs` calls `one_shot::run`, on the other side `<task>.rs` uses `stdio`; so faulty extensions do not crash the app |
| Editing settings | `change_settings(\|settings\| ...)`; use `update_settings` if it needs to return an error midway |
| Comparing two paths, reading attributes, modified time | `path::same_place`, `attributes::*`, `clock::modified_ms` in `crates/core`, do not rewrite |
| Running external programs | `Command` with separate arguments, never concatenate a shell string |

UI text and error messages are written in Vietnamese, in short sentences. Do not relax CSP, `additionalBrowserArgs`, or `capabilities/main.json` to make a feature work: that is what cuts network access from the file viewer.

When done, verify using the `verify-app` skill and document using the `track-feature` skill.
