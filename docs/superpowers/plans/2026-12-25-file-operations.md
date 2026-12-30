# File operations: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rename, create, copy, cut, paste, delete, and undo directly inside the app.

**Architecture:** Types, journal, and clipboard are pure Rust in `sfe-core`. Each command runs `IFileOperation` in a new `sfe-shell-host.exe --op` process and returns the list of completed operations; the app keeps an in-memory journal and builds reverse commands on undo. The UI only sends `id`.

**Tech Stack:** Rust 2024, `windows` 0.62, Tauri 2, React 19, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-25-file-operations-design.md`

## Global Constraints

- Work on branch `feat/file-operations` branched from `main` (95a09c9 or newer), in a separate worktree. Copy the spec and this plan into the branch in the first commit.
- Do not add new dependencies (enabling `windows` features and `windows::core::implement` is allowed).
- UI text and error messages are in Vietnamese; code comments follow the existing style.
- Deletes always go to the Recycle Bin; Windows must prompt before any permanent delete (`FOF_WANTNUKEWARNING`). `Shift Delete` does nothing.
- Undo never permanently deletes. The journal holds at most 50 operations, in memory only.
- The UI only sends `id`; filtered or hidden items do not accept commands; ambiguous names (`refuse_ambiguous`) are refused.
- Rust tests only touch files in `tempfile::tempdir()`; clean up anything moved to the Recycle Bin.
- App startup and browsing must not regress: first row under 100 ms, scroll p95 at most 20 ms.

## Review Focus

1. Holding `Ctrl V` or `Delete`: only one command runs (Task 7).
2. Stale `id` after a listing refresh: report "Item not found.", never act on a different file (Task 5).
3. Case-only rename (`a.txt` to `A.txt`): succeeds without reporting a collision (Task 3).
4. Pressing `Ctrl Z` twice in a row: each journal entry is consumed only once (Task 2).
5. Clipboard holds text, an image, or missing paths: report "Nothing to paste" or the Windows error, never crash (Task 4, 5).

## Files

| File | Role |
|---|---|
| `crates/core/src/fileop/mod.rs` (new) | `FileOp`, `Done`, `Report`, `check_name`, `free_name`, `plan_paste` |
| `crates/core/src/fileop/journal.rs` (new) | `Stamp`, `Journal`, `plan_undo` |
| `crates/core/src/clipboard.rs` (new) | Read and write files on the clipboard |
| `crates/shell/src/ops.rs` (new) | Run `IFileOperation` and record completed operations |
| `crates/shell/src/{main,lib,menu}.rs` | `--op` mode, `run_op`, return menu commands |
| `src-tauri/src/fileops.rs` (new) | Tauri commands and journal |
| `ui/src/ops/{useFileOps.ts,CommandBar.tsx,BlankMenu.tsx}` (new) | Command bar, blank-area menu, command invocations |
| `ui/src/{App.tsx,ipc.ts,listing/FileTable.tsx,listing/fakeIpc.ts,space/SpaceMap.tsx,app.css}` | Wire into the UI |

---

### Task 1: Operation types and naming rules

**Files:** Create `crates/core/src/fileop/mod.rs`; Modify `crates/core/src/lib.rs`; Test `crates/core/tests/fileop.rs`

**Interfaces — Produces:**
```rust
pub enum FileOp {
    Rename { path: PathBuf, name: String },
    NewFolder { dir: PathBuf, name: String },
    NewFile { dir: PathBuf, name: String },
    Delete { paths: Vec<PathBuf> },
    Copy { paths: Vec<PathBuf>, dest: PathBuf, keep_both: bool },
    Move { items: Vec<MoveItem> },
}
pub struct MoveItem { pub from: PathBuf, pub to_dir: PathBuf, pub name: Option<String> }
pub enum Done {
    Renamed { from: PathBuf, to: PathBuf, stamp: Stamp },
    Created { path: PathBuf, stamp: Stamp },
    Copied { to: PathBuf, stamp: Stamp, replaced: bool },
    Moved { from: PathBuf, to: PathBuf, stamp: Stamp, replaced: bool },
    Deleted { from: PathBuf, bin: Option<PathBuf> }, // None: permanently deleted
}
pub struct Report { pub done: Vec<Done>, pub aborted: bool, pub error: Option<SfeError> }
pub fn check_name(name: &str) -> Result<(), SfeError>;
pub fn free_name(dir: &Path, base: &str, ext: &str) -> String; // "New folder", "New folder (2)"
pub fn plan_paste(paths: Vec<PathBuf>, dest: &Path, cut: bool) -> Vec<FileOp>;
```
Every `PathBuf` crosses JSON as UTF-16 code units (`Vec<u16>`, `#[serde(with = ...)]`), since serde rejects non-Unicode names.
`Stamp` is defined in Task 2; Task 1 forward-declares it in `journal.rs`.

- [ ] **Step 1: Write tests**
```rust
#[test] fn names_windows_refuses() {
    for bad in ["", "  ", ".", "..", "a\\b", "a/b", "a:b", "a*", "a?", "a\"", "a<", "a>", "a|", "a.", "a ", "con", "NUL"] {
        assert!(check_name(bad).is_err(), "{bad:?}");
    }
    for good in ["a", ".gitignore", "báo cáo (2).docx"] { assert!(check_name(good).is_ok(), "{good}"); }
}
#[test] fn free_name_counts_up() { /* create "Tệp mới.txt" -> free_name(dir, "Tệp mới", ".txt") == "Tệp mới (2).txt" */ }
#[test] fn paste_splits_same_folder_items() {
    // cut: items already in dest are skipped, others become one Move.
    // copy: items in dest -> Copy{keep_both: true}, others -> Copy{keep_both: false}.
    // compare parent folders case-insensitively.
}
#[test] fn wire_keeps_non_unicode_names() { /* OsString::from_wide(&[0x61, 0xD800]) round-trips through serde_json */ }
```
- [ ] **Step 2:** `cargo test -p sfe-core --test fileop` — FAIL (module does not exist yet).
- [ ] **Step 3:** Implement the module; `check_name` reuses the reserved device list from `core::path`.
- [ ] **Step 4:** Re-run — PASS.
- [ ] **Step 5:** Commit `feat(core): file operation types and naming rules`.

### Task 2: Journal and undo logic

**Files:** Create `crates/core/src/fileop/journal.rs`; Test `crates/core/tests/journal.rs`

**Interfaces — Consumes:** `FileOp`, `Done`. **Produces:**
```rust
pub struct Stamp { pub dir: bool, pub size: u64, pub modified: u64, pub digest: u64 }
pub fn stamp(path: &Path) -> std::io::Result<Stamp>;
// file: size + modified, digest 0. Folder: size = modified = 0, digest = hash of (relative path, size, modified) for all descendants.
#[derive(Default)] pub struct Journal { /* Vec<Vec<Done>> */ }
impl Journal { pub fn push(&mut self, done: Vec<Done>); pub fn pop(&mut self) -> Option<Vec<Done>>; }
pub struct Undo { pub ops: Vec<FileOp>, pub skipped: u32, pub overwritten: u32, pub permanent: u32 }
pub fn plan_undo(done: &[Done]) -> Undo;
```
Rules for `plan_undo`: `Renamed` → `Rename`; `Created`, `Copied` → combine into one `Delete`; `Moved` → `Move` back to the old parent with the old name; `Deleted{bin: Some}` → `Move` from `bin` back to the old parent and name; `bin: None` → `permanent += 1`. `replaced` → `overwritten += 1`, left untouched. Missing target or mismatched `stamp` → `skipped += 1`. Entries inside a folder that already has a parent entry (not `replaced`) in the same journal entry are skipped. `push` ignores empty lists and keeps the 50 newest entries.

- [ ] **Step 1: Write tests**, one test per rule in a temp directory: `undo_rename`, `undo_copy_deletes_only_new_copies`, `skips_changed_file` (append to the file after taking its stamp → `skipped == 1`, `ops` empty), `skips_copied_folder_that_gained_items`, `skips_missing_target`, `replaced_is_counted_not_touched`, `nested_entries_collapse_into_parent`, `permanent_delete_is_reported`, `journal_keeps_50_newest`, `pop_returns_each_entry_once`.
- [ ] **Step 2:** `cargo test -p sfe-core --test journal` — FAIL.
- [ ] **Step 3:** Implement the module.
- [ ] **Step 4:** Re-run — PASS.
- [ ] **Step 5:** Commit `feat(core): undo journal`.

### Task 3: Run `IFileOperation` in a helper process

**Files:** Create `crates/shell/src/ops.rs`; Modify `crates/shell/src/{main,lib}.rs`, `crates/shell/Cargo.toml`; Test `crates/shell/tests/ops.rs`

**Interfaces — Produces:**
```rust
pub struct OpRequest { pub ops: Vec<FileOp>, pub owner: isize, pub recycle_only: bool, pub silent: bool }
/// Launches `sfe-shell-host.exe --op`, writes one JSON line, reads one `Report` line. Does not auto-retry.
pub fn run_op(exe: &Path, request: &OpRequest) -> Result<Report, SfeError>;
```
Decisions:
- STA, `OleInitialize`; one `IFileOperation` per `FileOp`, run sequentially, stopping when one is cancelled.
- Flags: `FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING`; `keep_both` adds `FOF_RENAMEONCOLLISION`; `silent` adds `FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI` (tests only).
- Completed items are captured via `IFileOperationProgressSink` (`#[implement]`), recorded only when `hrDelete`/`hrCopy`/etc. succeeds; `replaced` = destination already existed in `Pre*` and the final path is that exact destination.
- `recycle_only`: `PreDeleteItem` returns an error when `dwFlags` lacks `TSF_DELETE_RECYCLE_IF_POSSIBLE`.
- `Rename` and `NewFolder`/`NewFile` check `check_name` and whether the destination already exists (excluding itself on a case-only rename), returning "An item with this name already exists." instead of letting Windows prompt to overwrite.
- `run_op` calls `AllowSetForegroundWindow` for the child process; dialogs use `owner` as the owner window.

- [ ] **Step 1: Write tests** (all `silent: true`, through `run_op` with `CARGO_BIN_EXE_sfe-shell-host`):
  `renames_and_reports`, `rename_to_existing_name_fails_and_keeps_both`, `rename_case_only` (`a.txt` → `A.txt`), `creates_folder_and_file`,
  `copy_keep_both_reports_the_new_name`, `copy_over_existing_marks_replaced`,
  `merging_folder_undo_keeps_preexisting_files` (copy `a/` into a destination that already has `a/cu.txt`, run `plan_undo`, execute it, `cu.txt` remains),
  `move_reports_from_and_to`,
  `delete_reports_bin_path_and_restore_leaves_no_ghost` (delete, `plan_undo`, execute; the file returns to its original location and the Recycle Bin has no entry pointing to that path).
- [ ] **Step 2:** `cargo test -p sfe-shell --test ops` — FAIL.
- [ ] **Step 3:** Implement `ops.rs`, the `--op` branch in `main.rs`, and `run_op` in `lib.rs`.
  If the "no ghost" test fails when moving the `$R` file directly: look up the corresponding item in `FOLDERID_RecycleBinFolder` and invoke the `undelete` verb.
- [ ] **Step 4:** Re-run — PASS.
- [ ] **Step 5:** Commit `feat(shell): file operations in a helper process`.

### Task 4: Clipboard

**Files:** Create `crates/core/src/clipboard.rs`; Modify `crates/core/src/lib.rs`

**Interfaces — Produces:**
```rust
pub fn write(paths: &[PathBuf], cut: bool) -> Result<(), SfeError>; // CF_HDROP + "Preferred DropEffect" (2 = cut, 5 = copy)
pub fn read() -> Option<(Vec<PathBuf>, bool)>;                      // None when there is no CF_HDROP
pub fn clear() -> Result<(), SfeError>;
```
Declare `extern "system"` like `places.rs`. Separate `encode(paths) -> Vec<u8>` and `decode(&[u8]) -> Option<Vec<PathBuf>>` (`DROPFILES` block, UTF-16) so tests do not touch the clipboard.

- [ ] **Step 1: Write tests** in the module: `encode_decode_round_trip` (Vietnamese names, two paths), `decode_rejects_truncated_bytes` (no truncated length panics), and `#[ignore] clipboard_round_trip`.
- [ ] **Step 2:** `cargo test -p sfe-core clipboard` — FAIL.
- [ ] **Step 3:** Implement the module.
- [ ] **Step 4:** Re-run — PASS; manually run `-- --ignored` once.
- [ ] **Step 5:** Commit `feat(core): file clipboard`.

### Task 5: Tauri commands

**Files:** Create `src-tauri/src/fileops.rs`; Modify `src-tauri/src/{main,commands,space}.rs`, `crates/core/src/listing.rs` (add `pub fn dir(&self) -> &Path`)

**Interfaces — Produces** (Tauri command names, parameters):
```
file_delete(session, ids)            space_delete(session, id)
file_clipboard(session, ids, cut)    space_clipboard(session, id, cut)
file_rename(session, id, name)       file_new(session, folder: bool)
file_paste(session)                  file_paste_into(session, id)
file_undo()
```
Except for the two clipboard commands (which return `()`), all return:
```rust
#[serde(rename_all = "camelCase")]
pub struct OpSummary { pub message: String, pub names: Vec<String>, pub undoable: bool }
```
- `names`: names of the new items in the destination folder, so the UI can select them. `message`: "Deleted 2 items", "Copied 1 item", "N overwritten items cannot be recovered", "Skipped N modified items", "Permanently deleted, cannot be undone", "Nothing to paste", "Nothing left to undo".
- Paths are resolved via `Sessions::shell_paths`; space map uses `Spaces::target`. Paste requires a folder session (`Sessions::folder`); search results are refused.
- On a successful cut-paste (not `aborted`, no error), call `clipboard::clear()`.
- All commands run in `blocking`; the journal lock must not be held while an operation is running. After an operation: search results and space map call `refresh(id)` just like `show_context_menu`.
- `Report` is still recorded in the journal when `aborted` or when `error` is present.
- `file_undo` runs with `recycle_only: true`, all other commands with `false`; the result of an undo itself is not recorded in the journal.

- [ ] **Step 1: Write tests** in `fileops.rs` (the pure part: `fn run(journal, ops, runner)` accepting a mock runner): `stale_id_is_not_found` (closed session and filtered `id` → error "Item not found.", runner is not called), `partial_report_is_journaled`, `summary_texts`, `paste_with_empty_clipboard_does_nothing`, `paste_refused_on_search_session`.
- [ ] **Step 2:** `cargo test -p smart-file-explorer fileops` — FAIL.
- [ ] **Step 3:** Implement the module and register the commands in `main.rs`; get `owner` from the main window's HWND.
- [ ] **Step 4:** `cargo test --workspace` — PASS.
- [ ] **Step 5:** Commit `feat(app): file commands and undo`.

### Task 6: Context menu hands Delete, Paste, and Rename back

**Files:** Modify `crates/shell/src/{menu,lib}.rs`; Test `crates/shell/tests/menu.rs`

**Interfaces — Produces:** `MenuOutcome` adds `Delete`, `Paste`, `Rename` (JSON `"delete"`, `"paste"`, `"rename"`).
Decisions: `QueryContextMenu` adds `CMF_CANRENAME`; after selection, read the verb with `GetCommandString(GCS_VERBW)`; if it matches `delete`/`paste`/`rename`, return it without calling `InvokeCommand`. Other verbs or missing verbs execute as before. Extract `fn delegated(verb: &str) -> Option<MenuOutcome>`.

- [ ] **Step 1: Write tests:** `delegated_verbs` (the three verbs match case-insensitively; `"copy"`, `"cut"`, `"properties"` → `None`); `menu_offers_rename` (`host().list` for a file has one more item than before; verify by looking for "Rename" or "Đổi tên", skipping when Windows uses another language).
- [ ] **Step 2:** `cargo test -p sfe-shell --test menu` — FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(shell): hand delete, paste and rename back to the app`.

### Task 7: Shortcuts, command bar, and Undo button

**Files:** Create `ui/src/ops/{useFileOps.ts,CommandBar.tsx}`, `ui/src/App.ops.test.tsx`; Modify `ui/src/{App.tsx,ipc.ts,app.css}`, `ui/src/listing/fakeIpc.ts`

**Interfaces — Consumes:** commands from Task 5, `MenuOutcome` from Task 6. **Produces:**
```ts
export interface OpSummary { message: string; names: string[]; undoable: boolean }
// Ipc: fileDelete, fileClipboard, fileRename, fileNew, filePaste, filePasteInto, fileUndo, spaceDelete, spaceClipboard
export interface FileOps {
  remove(): void; copy(cut: boolean): void; paste(into?: number): void;
  create(folder: boolean): void; rename(id: number, name: string): void; undo(): void;
  status?: OpSummary;
  can: { edit: boolean; rename: boolean; paste: boolean };
}
```
`CommandBar({ ops, onRename })`: buttons "New" (New folder, New text file), "Cut", "Copy", "Paste", "Rename", "Delete"; unavailable buttons are `disabled`.
Decisions:
- Keys handled in `shortcut` in `App`: only when not typing (add `iframe` and the details pane to the condition), Settings closed, `!e.repeat`; when unhandled, do not call `preventDefault`.
- After an operation in List view: refresh; delete and cut keep scroll position; create, paste, and rename select `names` and scroll to them (use existing `restore`, do not set `top`).
- Footer: `status.message` with an "Undo" button when `undoable`.
- Failed command (including helper process crash): show the error, still refresh the listing, do not retry the command.
- When the Windows menu returns `"delete"`/`"paste"`/`"rename"`, call `remove()`, `paste(id if it is a single folder)`, or start renaming.

- [ ] **Step 1: Write tests:** `delete_key_deletes_selection`, `keys_do_nothing_while_typing` (focus in the filter box, address bar, or details pane; `Delete`, `Ctrl C/X/V/Z` do not call ipc), `shift_delete_and_key_repeat_ignored`, `ctrl_c_x_v_call_clipboard_and_paste`, `status_shows_undo_and_click_calls_it`, `buttons_disabled_without_selection`, `menu_delete_outcome_runs_app_delete`, `error_message_shown`.
- [ ] **Step 2:** `npm --prefix ui test -- --run App.ops` — FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npm --prefix ui test -- --run` and `npm --prefix ui run build` — PASS.
- [ ] **Step 5:** Commit `feat(ui): file commands, shortcuts and undo`.

### Task 8: Inline rename, new items, and blank-area menu

**Files:** Create `ui/src/ops/BlankMenu.tsx`; Modify `ui/src/{App.tsx,app.css}`, `ui/src/listing/FileTable.tsx`, `ui/src/App.ops.test.tsx`

**Interfaces — Produces:** `FileTableProps` adds `editing?: number; onEdit(name: string | null): void; onBlankMenu?(at: { x: number; y: number }): void`.
Decisions: the input pre-selects the part before the last dot (folders and `.gitignore` select the full name); Enter and blur save, Esc cancels; unchanged name does not call ipc; changing sessions exits edit mode. After `fileNew`, the new item enters edit mode. Blank-area menu: "Paste", "New folder", "New text file", closed with Esc or clicking outside. Empty folders can also open this menu.

- [ ] **Step 1: Write tests:** `f2_edits_and_enter_renames`, `escape_cancels`, `selects_stem_only`, `blur_saves_once` (Enter followed by blur only calls once), `failed_rename_keeps_old_name_and_shows_reason`, `new_folder_starts_editing`, `blank_menu_on_empty_folder`.
- [ ] **Step 2:** `npm --prefix ui test -- --run App.ops` — FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(ui): inline rename and new items`.

### Task 9: Search results and Space map

**Files:** Modify `ui/src/{App.tsx,ops/useFileOps.ts,space/SpaceMap.tsx}`, `ui/src/App.ops.test.tsx`

**Interfaces:** `SpaceMapProps.onSelect(row?: SpaceRow, session?: number)`.
Follow the "By view" table in the spec. The currently focused root folder and grouped tiles cannot be deleted (`onSelect` already omits grouped tiles; also check that `row.id` differs from the root).

- [ ] **Step 1: Write tests:** `search_allows_delete_across_folders_but_not_paste`, `map_delete_uses_space_command`, `map_has_no_rename_or_paste`, `map_focus_folder_cannot_be_deleted`.
- [ ] **Step 2:** FAIL. - [ ] **Step 3:** Implement. - [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(ui): file commands in search and the space map`.

### Task 10: Verify the whole branch

**Files:** Create `docs/gates/file-operations.md`

- [ ] **Step 1:** `cargo test --workspace --locked`, `npm --prefix ui test -- --run`, `npm --prefix ui run build` — all pass.
- [ ] **Step 2:** `cargo build --release -p smart-file-explorer -p sfe-shell -p sfe-cli`, then `node scripts/gate-scroll.mjs` — first row under 100 ms, p95 at most 20 ms. Record the numbers in the gate file.
- [ ] **Step 3:** Write a manual test checklist for the user, using sample files only: name collision dialog; progress and Stop then Ctrl Z; cut in app and paste in File Explorer and vice versa; delete on a USB drive (must prompt first); Delete and Rename from the context menu; closing the app while copying.
- [ ] **Step 4:** Commit `docs: file operation gate results`.
