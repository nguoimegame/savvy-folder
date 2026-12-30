# Smart File Explorer, phase 1: Foundation. Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Tauri app that opens a 100,000-file folder smoothly, has a native context menu and drag-and-drop, supports theme switching, views files via extensions, and lets AI read files over MCP.

**Architecture:** The `sfe-core` core (Rust, unaware of Tauri) holds the file listing, themes, extensions, and action registry. The Tauri app and the `sfe` command (MCP) are two thin layers calling that same core. React only renders visible rows; Windows shell extensions run in a helper process; file viewer extensions run in a sandboxed iframe.

**Tech Stack:** Rust 1.100, Tauri 2.13 (do not use 3.0 alpha), `windows` 0.62, `drag` 2.2, `rmcp` 3.17, `schemars` 1.2, React 19, TypeScript 7, Vite 8, Vitest 5, `@tanstack/react-virtual` 3, `playwright-core` 1.66.

**Spec:** `docs/superpowers/specs/2026-12-25-smart-file-explorer-design.md`

## Global Constraints

- Windows 11 x64 only. UI text and error messages are in Vietnamese; tool descriptions for AI are in English.
- Show the first row in under 100 ms when the folder is cached; scroll at about 60 fps; idle RAM under 300 MB.
- React never holds the full listing and never sends self-assembled paths: it only sends the row's `session` and `id`.
- In this phase, no app action writes, renames, or deletes user files on its own.
- AI is off by default. Do not send file contents over the network.
- User data lives in `%APPDATA%\SmartFileExplorer\` (`settings.json`, `themes\`, `extensions\`). Tests always use a temporary folder and never touch this folder.
- Commit after each task.

## Review Focus

1. **Unusual file names** (invalid Unicode, paths over 260 characters): still display and open the right file. Tested in Task 1.
2. **Changing the sort order while an old page is in flight:** must not show stale rows in the wrong place; the selected item remains that same file. Tested in Task 2.
3. **Extension hangs or infinite-loops:** the app stays clickable; the viewer reports an error after 5 seconds. Tested in Task 7.
4. **AI escaping allowed folders** (`..`, junction) **or reading a OneDrive cloud-only file:** rejected without downloading the file. Tested in Task 8.
5. **Corrupted `settings.json` or theme from a half-finished manual edit:** the app still opens and keeps the broken copy for recovery. Tested in Task 5.

## File Structure

```
Cargo.toml                     workspace
crates/core/src/               error.rs  listing.rs  settings.rs  theme.rs  extension.rs  access.rs  action.rs  actions/
crates/shell/src/              lib.rs (caller side)  main.rs → sfe-shell-host.exe (context menu)
crates/cli/src/main.rs         sfe.exe: mcp, ext check, theme check
src-tauri/src/                 main.rs  commands.rs  ext_protocol.rs
ui/src/                        ipc.ts  App.tsx  listing/  theme/  viewer/  settings/
extensions/text|image/         built-in viewers;  extensions/_sdk/sfe-viewer.js
themes/light.json dark.json
tests/fixtures/ext-hostile|ext-hang/
scripts/gate-scroll.mjs
docs/extending/                viewer.md  theme.md  ai.md  *.schema.json
docs/gates/phase-1.md          measurements
```

Order: 1 → 2 → 3 and 4 (**stop point**) → 5 → 6 → 7. Task 8 only needs 1 and 5; Task 9 needs 5, 6, 8.

---

### Task 1: Folder-reading core

**Files:** Create `Cargo.toml`, `.gitignore`, `crates/core/{Cargo.toml,src/lib.rs,src/error.rs,src/listing.rs}`. Test `crates/core/tests/{listing.rs,perf.rs}`

**Interfaces — Produces:**
```rust
pub enum ErrorCode { NotFound, AccessDenied, DriveGone, CloudOnly, OutsideScope, Disabled, TooLarge, Unsupported, Invalid, Io }
pub struct SfeError { pub code: ErrorCode, pub message: String }          // Serialize; Vietnamese message
pub enum Kind { Folder, File }
pub enum SortKey { Name, Modified, Size }
pub struct View { pub key: SortKey, pub desc: bool, pub filter: String, pub show_hidden: bool }
pub struct Row { pub id: u32, pub name: String, pub ext: String, pub kind: Kind, pub size: Option<u64>, pub modified_ms: i64, pub cloud_only: bool }
pub struct Page { pub version: u64, pub total: u32, pub rows: Vec<Row> }
pub enum ListEvent { Progress { version: u64, total: u32 }, Done { version: u64, total: u32 }, Failed { error: SfeError } }
impl Listing {
    pub fn open(dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing>; // reads on a background thread
    pub fn page(&self, start: u32, len: u32) -> Page;       // max len 500
    pub fn set_view(&self, view: View) -> u64;              // returns new version
    pub fn path_of(&self, id: u32) -> Option<PathBuf>;
    pub fn cancel(&self);
}
```
All DTO types use serde `camelCase`; event enums have tag `type`.

**Decisions:**
- Read using `std::fs::read_dir`, keeping names as `OsString`; `Row.name` is a lossy copy for display only. `ext` is lowercase without a dot.
- `id` is the read order and does not change when sorting. `version` increments each time the order changes.
- Name sort keys are computed once per file via `LCMapStringEx` with `LCMAP_SORTKEY | SORT_DIGITSASNUMBERS | NORM_IGNORECASE`, locale `vi-VN`. Compare bytes thereafter.
- Folders always appear before files. While reading, re-sort and emit `Progress` at 256, 2,048, and 16,384 items, then a final time at `Done`.
- The filter strips accents and case: NFD, remove combining marks, `đ` to `d`.
- `cloud_only` when `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` is set.

- [ ] **Step 1: Create the workspace** with `git init`, the `sfe-core` crate, and the type declarations above so it compiles (`todo!()` bodies).
- [ ] **Step 2: Write tests** in `listing.rs`, using `tempfile`. Helpers `open_wait(dir, view) -> Arc<Listing>` waits for `Done`, `names(&Listing) -> Vec<String>`.
```rust
#[test] fn sorts_naturally_folders_first() {
    // file10.txt, file2.txt, Đà Lạt.txt, dz.txt, folder "z"
    assert_eq!(names(&l), ["z", "dz.txt", "Đà Lạt.txt", "file2.txt", "file10.txt"]);
}
#[test] fn filter_ignores_vietnamese_marks() { /* "Hợp đồng.pdf", "ảnh.png"; filter "hop dong" */ assert_eq!(names(&l), ["Hợp đồng.pdf"]); }
#[test] fn ids_survive_reorder() { /* find id of a.txt, set_view(desc), version increments */ assert_eq!(l.path_of(id).unwrap().file_name().unwrap(), "a.txt"); }
#[test] fn invalid_unicode_name_resolves_to_real_file() { /* OsString::from_wide(&[0x61, 0xD800]) */ assert!(l.path_of(id).unwrap().exists()); }
#[test] fn long_path_is_listed() { /* path over 300 characters */ assert_eq!(l.page(0, 10).total, 1); }
#[test] fn missing_folder_reports_not_found() { assert!(matches!(event, ListEvent::Failed { error } if error.code == ErrorCode::NotFound)); }
#[test] fn hidden_files_are_skipped_by_default() { assert_eq!(names(&l), ["visible.txt"]); }
#[test] fn page_past_end_is_empty() { assert!(l.page(999, 50).rows.is_empty()); }
```
- [ ] **Step 3: Run** `cargo test -p sfe-core`. Expected: FAIL due to `todo!()`.
- [ ] **Step 4: Implement bodies** in `listing.rs` and `error.rs`.
- [ ] **Step 5: Re-run** `cargo test -p sfe-core`. Expected: all PASS.
- [ ] **Step 6: Write performance test** `perf.rs`, marked `#[ignore]`. Create 100,000 empty files once at `target/fixtures/100k` using 8 threads, reusing them next time. Read one pass to warm the cache, then measure:
```rust
assert!(first_progress < Duration::from_millis(50));
assert!(done < Duration::from_millis(1500));
assert!(set_view_time < Duration::from_millis(100));
```
- [ ] **Step 7: Run** `cargo test -p sfe-core --release --test perf -- --ignored`. Expected: PASS.
- [ ] **Step 8: Commit** `feat(core): read, sort and filter folders in Rust`

---

### Task 2: App window and 100,000-row list (gate 1)

**Files:** Create `src-tauri/{Cargo.toml,tauri.conf.json,build.rs,capabilities/main.json,src/main.rs,src/commands.rs}`, `ui/{package.json,vite.config.ts,index.html,src/main.tsx,src/App.tsx,src/ipc.ts,src/listing/useListing.ts,src/listing/FileTable.tsx}`, `scripts/gate-scroll.mjs`. Test `ui/src/listing/*.test.tsx`

**Interfaces:**
- Consumes: `Listing`, `View`, `Page`, `ListEvent` (Task 1).
- Produces, Tauri commands and TypeScript declarations in `ipc.ts`:
```ts
openDir(path: string, view: View, onEvent: (e: ListEvent) => void): Promise<number>  // session
rows(session: number, start: number, len: number): Promise<Page>
setView(session: number, view: View): Promise<number>
closeDir(session: number): Promise<void>
useListing(ipc: Ipc, path: string, view: View): { total: number; version: number; row(i: number): Row | undefined; ensure(start: number, end: number): void; error?: SfeError; done: boolean; session?: number }
<FileTable listing selected={Set<number>} onSelect onOpen onContextMenu onDragOut />   // select by Row.id
```

**Decisions:**
- `useListing` fetches chunks of 200 rows, cached by `version`. Pages whose `version` differs from the current one are discarded and re-requested.
- `FileTable` uses `@tanstack/react-virtual`, 37 px row height, `overscan` 12. Rows without data yet render a gray placeholder.
- In this phase `App.tsx` only has an address box, the table, and a right pane. Tabs, sidebar, and command bar belong to plan 2.
- The app accepts `--open <dir>`. Capability `main` is bound only to window `main` and does not declare `remote`.
- App CSP: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src ipc: http://ipc.localhost; frame-src http://sfe-ext.localhost`.

- [ ] **Step 1: Scaffold** Tauri + Vite + React in `src-tauri` and `ui`, add to workspace. Run: `npm --prefix ui ci; cargo build -p smart-file-explorer`. Expected: builds cleanly.
- [ ] **Step 2: Write tests** with a mock `Ipc`:
```tsx
it("bỏ trang của version cũ")        // old rows() returns after setView → row(0) is the new row, not the old one
it("giữ mục đang chọn khi đổi thứ tự") // select id 7, change sort order → row with aria-selected="true" is still file id 7
it("chỉ vẽ dòng nhìn thấy")          // total 100000, viewport height 740 → DOM row count ≤ 50
it("hiện lỗi không có quyền")        // Failed accessDenied → "You don't have permission to open this folder." and "Retry" button
it("báo thư mục trống")              // Done total 0 → "This folder is empty"
```
- [ ] **Step 3: Run** `npm --prefix ui test -- --run`. Expected: FAIL.
- [ ] **Step 4: Implement** `useListing.ts`, `FileTable.tsx`, `App.tsx`, `commands.rs` (hold `Mutex<HashMap<u32, Arc<Listing>>>`; opening a new folder calls `cancel` on the old session).
- [ ] **Step 5: Re-run** UI tests. Expected: PASS.
- [ ] **Step 6: Write `gate-scroll.mjs`.** Launch the release build with `--open target/fixtures/100k` and environment variable `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, connect via `playwright-core` `connectOverCDP`. Measure three numbers, print JSON, exit code 1 if any fail:
  - `firstRowMs` from `openDir` to first row painted: under 100
  - `frameP95Ms` over 5 seconds of scrolling: at most 20
  - `idleMb`, total private working set of the app and WebView2 child processes after 10 seconds idle: under 300
- [ ] **Step 7: Run** `npm --prefix ui run build; cargo build --release -p smart-file-explorer; node scripts/gate-scroll.mjs`. Expected: all three pass. Record the numbers in `docs/gates/phase-1.md`.
- [ ] **Step 8: Commit** `feat(app): virtualized file table backed by Rust`

---

### Task 3: Windows context menu (gate 2)

**Files:** Create `crates/shell/{Cargo.toml,src/lib.rs,src/main.rs,src/menu.rs}`. Modify `src-tauri/src/commands.rs`, `ui/src/ipc.ts`, `ui/src/App.tsx`. Test `crates/shell/tests/menu.rs`

**Interfaces:**
- Consumes: `Listing::path_of`.
- Produces:
```rust
pub struct MenuItem { pub title: String, pub children: Vec<MenuItem> }
pub enum MenuOutcome { Invoked, Cancelled }
impl ShellHost {
    pub fn new(exe: PathBuf) -> Self;                                    // starts on demand
    pub fn list(&self, paths: &[PathBuf]) -> Result<Vec<MenuItem>, SfeError>;
    pub fn show(&self, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<MenuOutcome, SfeError>; // None = at cursor
}
```
TypeScript: `showContextMenu(session: number, ids: number[]): Promise<"invoked" | "cancelled">`

**Decisions:**
- `sfe-shell-host.exe` receives and returns JSON lines over stdin/stdout. Paths are sent as UTF-16 code-unit arrays so unusual names are not mangled.
- The helper process runs an STA thread, uses `IShellFolder::GetUIObjectOf` to obtain `IContextMenu`, and forwards messages to `IContextMenu2/3` so submenus populate. The app calls `AllowSetForegroundWindow` before showing the menu.
- Keep one helper process standing by; if it dies, restart on the next call.
- After `invoked`, the UI reopens the folder to pick up changes (automatic watching belongs to plan 2).

- [ ] **Step 1: Write tests**
```rust
#[test] fn lists_standard_commands() { assert!(!host.list(&[file]).unwrap().is_empty()); }
#[test] fn lists_third_party_commands() { // runs only when SFE_EXPECT_MENU is set; searches submenus too
    assert!(contains(&items, &std::env::var("SFE_EXPECT_MENU").unwrap())); }
#[test] fn recovers_after_host_dies() { host.kill_for_test(); assert!(host.list(&[file]).is_ok()); }
#[test] fn missing_file_is_not_found() { assert_eq!(err.code, ErrorCode::NotFound); }
```
- [ ] **Step 2: Run** `cargo test -p sfe-shell`. Expected: FAIL.
- [ ] **Step 3: Implement** `menu.rs`, `main.rs`, `lib.rs`; wire the `show_context_menu` command.
- [ ] **Step 4: Run** `$env:SFE_EXPECT_MENU='TortoiseGit'; cargo test -p sfe-shell`. Expected: PASS.
- [ ] **Step 5: Manual test** in the app: right-click a file in a temp folder, confirm the Windows menu includes TortoiseGit, choose Properties and confirm the dialog opens. Record in `docs/gates/phase-1.md`.
- [ ] **Step 6: Commit** `feat(shell): native context menu in a helper process`

---

### Task 4: Drag files to other apps (gate 3)

**Files:** Create `src-tauri/src/drag_out.rs`, `src-tauri/icons/drag.png`. Modify `src-tauri/src/commands.rs`, `ui/src/ipc.ts`, `ui/src/listing/FileTable.tsx`. Test `ui/src/listing/FileTable.test.tsx`

**Interfaces — Produces:** `startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">`

**Decisions:** use the `drag` 2.2 crate (not the JS plugin, so the UI does not send paths), **copy-only** mode in this phase. Start dragging when holding the left mouse button and moving past 5 px. Dragging an unselected row drags only that row; dragging a selected row drags the whole selection.

- [ ] **Step 1: Write UI tests**
```tsx
it("kéo cả nhóm đang chọn")     // select 1,2,3; drag row 2 → onDragOut([1,2,3])
it("kéo dòng chưa chọn thì chỉ dòng đó") // select 1; drag row 5 → onDragOut([5])
it("di dưới 5 px vẫn là bấm")   // onDragOut is not called, onSelect is called
```
- [ ] **Step 2: Run** UI tests. Expected: FAIL. **Step 3: Implement** `drag_out.rs` and pointer handling. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Manual test** with a file in a temp folder: drop into File Explorer, into Notepad, and press Esc mid-drag. All three work properly, and the original file remains intact. Record in `docs/gates/phase-1.md`.
- [ ] **Step 6: Commit** `feat(app): drag files to other apps`

> **STOP POINT.** Report the three gate results to the user. If any gate fails and cannot be fixed, stop and revisit the choice of Tauri before continuing. The Rust core can be kept even if the UI changes.

---

### Task 5: Settings and themes

**Files:** Create `crates/core/src/{settings.rs,theme.rs}`, `themes/{light,dark}.json`, `ui/src/theme/{applyTheme.ts,ThemePicker.tsx}`. Modify `commands.rs`, `ipc.ts`, `App.tsx`. Test `crates/core/tests/{settings.rs,theme.rs}`, `ui/src/theme/applyTheme.test.ts`

**Interfaces — Produces:**
```rust
pub struct Settings { pub theme: String /* "system" */, pub ai: AiSettings }
pub struct AiSettings { pub enabled: bool /* false */, pub roots: Vec<PathBuf> /* [] */ }
pub fn load_settings(dir: &Path) -> Settings;                 // broken file → rename to settings.broken.json, return defaults
pub fn save_settings(dir: &Path, s: &Settings) -> Result<(), SfeError>; // write temp file then rename
pub struct Issue { pub path: String, pub message: String }
pub struct Theme { pub id: String, pub name: String, pub appearance: Appearance /* Light|Dark */, pub tokens: BTreeMap<String, String> }
pub fn parse_theme(json: &str) -> Result<Theme, Vec<Issue>>;
pub struct ThemeSet { pub themes: Vec<Theme>, pub problems: Vec<(PathBuf, Vec<Issue>)> }
pub fn load_themes(builtin: &Path, user: &Path) -> ThemeSet;
```
TypeScript: `applyTheme(root: HTMLElement, theme: Theme): void` sets CSS variables `--<token>` and `color-scheme`.

**Decisions:**
- All 18 tokens, values `#rrggbb` or `#rrggbbaa`. Unknown, missing, or malformed tokens are errors, so a theme cannot inject CSS.
- Minimum contrast 4.5 for the pairs `ink/surface`, `ink/panel`, `ink/sel`, `mute/surface`, `mute/panel`, `onacc/acc`.
- Reload themes when the window regains focus, so editing a JSON file and returning to the app shows the update. If the active theme has an error, keep the current colors and show the error in the picker.

| Token | light | dark | | Token | light | dark |
|---|---|---|---|---|---|---|
| bg | #eef1f0 | #121617 | | folder | #d99a2b | #e3ae4c |
| panel | #f7f9f8 | #181d1e | | doc | #2f66b5 | #7fb0f2 |
| surface | #ffffff | #1e2425 | | img | #8a4fa8 | #cb9be4 |
| ink | #1a2023 | #e8eceb | | vid | #b8472f | #f09078 |
| mute | #56616a | #a3aeb0 | | sheet | #2c7a45 | #7cc992 |
| line | #dbe1df | #313a3b | | app | #5f6b73 | #a3aeb0 |
| hover | #eaefed | #283031 | | mark | #fbe6a8 | #5d4a12 |
| sel | #d8ece4 | #1f4337 | | shadow | #14201c2e | #00000080 |
| acc | #0f6b54 | #67cfab | | onacc | #ffffff | #0c1f18 |

- [ ] **Step 1: Write tests**
```rust
#[test] fn builtin_themes_are_valid() { /* both files parse Ok, all 18 tokens */ }
#[test] fn rejects_css_in_value() { /* "acc": "red;}body{" */ assert_eq!(issues[0].path, "tokens.acc"); }
#[test] fn reports_every_problem_at_once() { /* missing ink, extra foo */ assert_eq!(issues.len(), 2); }
#[test] fn rejects_low_contrast() { /* ink = surface */ assert!(issues[0].message.contains("4,5")); }
#[test] fn broken_user_theme_does_not_hide_others() { assert_eq!((set.themes.len(), set.problems.len()), (2, 1)); }
#[test] fn broken_settings_are_kept_and_defaults_used() { assert!(dir.join("settings.broken.json").exists()); assert!(!s.ai.enabled); }
#[test] fn settings_round_trip() { assert_eq!(load_settings(dir), saved); }
```
- [ ] **Step 2: Run** `cargo test -p sfe-core --test theme --test settings`. Expected: FAIL. **Step 3: Implement** both modules and both theme files. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Write tests** for `applyTheme` (sets all 18 variables, switches `color-scheme`), then `ThemePicker` with "Match Windows", each theme, and the list of broken themes with reasons. Run: UI tests. Expected: PASS.
- [ ] **Step 6: Replace all colors in the UI** with variables. Run: `rg -n "#[0-9a-fA-F]{3,8}\b" ui/src -g "!*.test.*"`. Expected: no matches.
- [ ] **Step 7: Commit** `feat: settings and JSON themes`

---

### Task 6: Load extensions and serve their files

**Files:** Create `crates/core/src/extension.rs`, `src-tauri/src/ext_protocol.rs`. Modify `src-tauri/src/main.rs`, `commands.rs`, `ipc.ts`. Test `crates/core/tests/extension.rs`

**Interfaces — Produces:**
```rust
pub struct Manifest { pub api: u32, pub id: String, pub name: String, pub version: String, pub entry: String, pub extensions: Vec<String>, pub max_bytes: u64 }
pub struct Asset { pub bytes: Vec<u8>, pub mime: &'static str }
pub fn check_extension(dir: &Path) -> Result<Manifest, Vec<Issue>>;
impl ExtensionStore {
    pub fn load(builtin: &Path, user: &Path) -> Self;
    pub fn viewer_for(&self, ext: &str) -> Option<&Manifest>;
    pub fn asset(&self, id: &str, rel: &str) -> Result<Asset, SfeError>;
    pub fn problems(&self) -> &[(PathBuf, Vec<Issue>)];
}
```
TypeScript: `viewerFor(ext: string): Promise<Manifest | null>`

Sample manifest: `{ "api": 1, "id": "text", "name": "Văn bản", "version": "1.0.0", "entry": "index.html", "extensions": ["txt", "md"], "maxBytes": 1048576 }`

**Decisions:**
- `id` matches `^[a-z0-9-]{2,40}$` and equals the folder name; `api` must be 1; `maxBytes` from 1 to 536870912; `extensions` are lowercase, without dots, non-empty.
- User extensions win over built-in ones for the same format; within the same tier, order by `id`. Cannot collide with a built-in `id`.
- Address `http://sfe-ext.localhost/<id>/<file>`; `/_sdk/sfe-viewer.js` is the shared library.
- `asset` normalizes the path and rejects escapes outside the extension folder, including via junctions.
- Every response includes `X-Content-Type-Options: nosniff`, `Access-Control-Allow-Origin: *`, and CSP: `default-src 'none'; script-src http://sfe-ext.localhost 'wasm-unsafe-eval'; style-src http://sfe-ext.localhost 'unsafe-inline'; img-src http://sfe-ext.localhost blob: data:; media-src blob:; font-src http://sfe-ext.localhost; connect-src 'none'; form-action 'none'; base-uri 'none'`.

- [ ] **Step 1: Write tests**
```rust
#[test] fn user_viewer_wins_over_builtin() { assert_eq!(store.viewer_for("txt").unwrap().id, "my-text"); }
#[test] fn format_lookup_ignores_case() { assert!(store.viewer_for("TXT").is_some()); }
#[test] fn asset_cannot_escape() { for p in ["../secret.txt", "..%2fsecret.txt", "C:/Windows/win.ini", "link/secret.txt"] { assert!(store.asset("text", p).is_err()); } }
#[test] fn check_lists_all_manifest_issues() { /* uppercase id, api 2, missing entry */ assert_eq!(issues.len(), 3); }
#[test] fn bad_extension_does_not_block_good_ones() { assert!(store.viewer_for("txt").is_some()); assert_eq!(store.problems().len(), 1); }
```
- [ ] **Step 2: Run** `cargo test -p sfe-core --test extension`. Expected: FAIL. **Step 3: Implement** `extension.rs` and `ext_protocol.rs`. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: load viewer extensions`

---

### Task 7: File viewer and two built-in viewers

**Files:** Create `ui/src/viewer/{protocol.ts,ViewerHost.tsx}`, `extensions/_sdk/sfe-viewer.js`, `extensions/text/*`, `extensions/image/*`, `tests/fixtures/{ext-hostile,ext-hang}/*`, `scripts/check-sandbox.mjs`. Modify `commands.rs`, `ipc.ts`, `App.tsx`. Test `ui/src/viewer/ViewerHost.test.tsx`

**Interfaces:**
- Consumes: `viewerFor`, `Theme`, `Listing::path_of`.
- Produces: `readRange(session: number, id: number, offset: number, len: number): Promise<ArrayBuffer>` (up to 4 MiB per call) and `<ViewerHost session row theme />`.
- Messages, every message has `sfe: 1` and `openId`:
```ts
type ToViewer = { type: "open"; file: { name: string; ext: string; size: number }; theme: Theme } | { type: "theme"; theme: Theme } | { type: "data"; req: number; bytes: ArrayBuffer } | { type: "denied"; req: number; message: string };
type FromViewer = { type: "ready" } | { type: "shown" } | { type: "read"; req: number; offset: number; len: number } | { type: "fail"; message: string };
```
- Library for extension authors:
```js
sfeViewer({ async open(file, ctx) {}, theme(theme) {} })   // theme() is optional
ctx.read(offset, len); ctx.readAll(); ctx.text();          // text(): UTF-8, UTF-16 with BOM, finally windows-1258
```
The SDK automatically sets `--sfe-<token>` variables and sends `shown` when `open` completes, or `fail` when `open` throws.

**Decisions:**
- `<iframe sandbox="allow-scripts">`. Accept only messages whose `event.source` matches the iframe and whose `openId` is current.
- Extensions cannot specify a file: `read` always refers to the currently open file. For files larger than `maxBytes`: `ctx.read` still works within that bound, `readAll` and `text` return the prefix; the viewer frame displays "Showing first 1 MB" using the actual figure.
- If `shown` does not arrive within 5 seconds, unmount the iframe, show "Viewer is not responding." and a "Retry" button. If no viewer exists, show "No viewer available for .xyz files". For cloud-only files, show a "Download to preview" button without downloading automatically.
- `text`: txt, md, log, json, csv, xml, yaml, toml, ini, js, ts, tsx, css, html, py, rs, cs, java, sql, ps1, sh. Rendered via `textContent`. `image`: png, jpg, jpeg, gif, webp, bmp, svg, rendered via `<img>` from a blob, `maxBytes` 100 MB.

- [ ] **Step 1: Write UI tests**
```tsx
it("bỏ tin từ cửa sổ khác")          // unknown event.source → readRange is not called
it("bỏ tin của file trước")          // old openId → no data returned
it("từ chối đọc quá maxBytes")       // → denied
it("báo treo sau 5 giây")            // fake timers → "Viewer is not responding.", iframe unmounted
it("không tự tải file đám mây")      // cloudOnly → "Download to preview" button, readRange is not called
```
- [ ] **Step 2: Run.** Expected: FAIL. **Step 3: Implement** `protocol.ts`, `ViewerHost.tsx`, the SDK, both viewers, and the `read_range` command. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Verify isolation in the real app.** `ext-hostile` tries each method and writes the results to the screen; `check-sandbox.mjs` launches the app over CDP with `--ext-dir tests/fixtures` and a local HTTP server counting requests, and confirms **all** fail:
  - calling `window.__TAURI_INTERNALS__.invoke("open_dir")` and sending directly to `http://ipc.localhost`
  - `fetch`, `WebSocket`, `<img src>`, and navigating itself to the local server
  - reading `parent.document`, `localStorage`

  With `ext-hang` (infinite loop): while hung, clicking another row must respond in under 500 ms. Run: `node scripts/check-sandbox.mjs`. Expected: `0 lọt, app vẫn phản hồi`.

  If Tauri commands are callable from the iframe: block them in Rust with a random token generated per app launch, handed only to the main frame and verified on every command; re-run until it passes. Do not proceed while anything leaks.
- [ ] **Step 6: Commit** `feat: sandboxed file viewers with text and image`

---

### Task 8: Action registry and AI permissions

**Files:** Create `crates/core/src/{access.rs,action.rs}`, `crates/core/src/actions/{mod.rs,list_roots.rs,list_folder.rs,file_info.rs,read_text.rs,find_by_name.rs}`. Test `crates/core/tests/{access.rs,actions.rs}`

**Interfaces:**
- Consumes: `Listing`, `AiSettings`, `SfeError`.
- Produces:
```rust
pub enum Caller { User, Ai(AiSettings) }
impl Caller { pub fn check(&self, path: &Path) -> Result<PathBuf, SfeError>; }   // returns canonicalized real path
pub enum Risk { Read, Change }
pub struct ActionSpec { pub id: &'static str, pub title: &'static str, pub description: &'static str, pub risk: Risk, pub input_schema: serde_json::Value }
pub trait Action: Send + Sync { fn spec(&self) -> ActionSpec; fn run(&self, caller: &Caller, input: Value) -> Result<Value, SfeError>; }
impl Registry { pub fn standard() -> Self; pub fn specs(&self) -> Vec<ActionSpec>; pub fn run(&self, id: &str, caller: &Caller, input: Value) -> Result<Value, SfeError>; }
```

| Action | Input | Output |
|---|---|---|
| `list_roots` | none | `roots` |
| `list_folder` | `path`, `offset`=0, `limit`=200 (max 500) | `total`, `items[{path,name,kind,size,modified}]` |
| `file_info` | `path` | a single `item` |
| `read_text` | `path`, `offset`=0, `max_bytes`=65536 (max 262144) | `text`, `size`, `truncated` |
| `find_by_name` | `root`, `query`, `limit`=50 (max 200) | `items`, `stopped_early` |

**Decisions:**
- Permissions are checked in `Registry::run` and in each action via `Caller::check`: `canonicalize` both root and target, then compare component by component. `Registry::run` rejects `Risk::Change` from AI.
- `find_by_name` strips accents like the Task 1 filter, does not follow symlinks or junctions, and stops after 10 seconds.
- `read_text` rejects binary files (a 0 byte in the first 8 KB with no UTF-16 BOM) with `Unsupported`, and cloud-only files with `CloudOnly`.
- `modified` is ISO 8601. Schemas are generated with `schemars`; unknown parameters are errors.

- [ ] **Step 1: Write tests**
```rust
#[test] fn ai_is_off_by_default() { assert_eq!(err.code, ErrorCode::Disabled); }
#[test] fn ai_cannot_leave_roots() { for p in [dotdot, junction_out, sibling_with_same_prefix] { assert_eq!(check(p).code, ErrorCode::OutsideScope); } } // C:\a\docs vs C:\a\docs2
#[test] fn change_actions_are_refused_for_ai() { assert_eq!(err.code, ErrorCode::Disabled); }
#[test] fn cloud_only_file_is_not_read() { assert_eq!(err.code, ErrorCode::CloudOnly); } // attributes passed through pure helper is_cloud_only(u32)
#[test] fn read_text_truncates() { assert_eq!((out["truncated"].as_bool(), out["size"].as_u64()), (Some(true), Some(100_000))); }
#[test] fn read_text_rejects_binary() { assert_eq!(err.code, ErrorCode::Unsupported); }
#[test] fn find_does_not_follow_junction_loop() { assert_eq!(items.len(), 1); }
#[test] fn every_action_has_schema_and_description() { for s in Registry::standard().specs() { assert!(s.description.len() > 20 && s.input_schema["type"] == "object"); } }
```
- [ ] **Step 2: Run** `cargo test -p sfe-core --test access --test actions`. Expected: FAIL. **Step 3: Implement** the modules. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): action registry with scoped AI access`

---

### Task 9: `sfe` CLI for AI, settings screen, and extension docs

**Files:** Create `crates/cli/{Cargo.toml,src/main.rs,src/mcp.rs,src/check.rs}`, `ui/src/settings/SettingsPanel.tsx`, `docs/extending/{viewer.md,theme.md,ai.md,theme.schema.json,manifest.schema.json}`. Modify `App.tsx`, `commands.rs`. Test `crates/cli/tests/{mcp.rs,check.rs}`, `ui/src/settings/SettingsPanel.test.tsx`

**Interfaces — Consumes:** `Registry`, `Caller`, `load_settings`, `check_extension`, `parse_theme`.

**Produces:**
- `sfe mcp`: MCP over stdio. Tool list comes from `Registry::specs()` with `Risk::Read`. Re-reads `settings.json` on **every** call, so revoking access takes effect immediately.
- `sfe ext check <folder> [--json]`, `sfe theme check <file> [--json]`. Exit code 0 when valid, 1 on errors. JSON: `{ "ok": bool, "issues": [{ "path", "message" }] }`.
- Environment variable `SFE_DATA_DIR` overrides the data folder for tests.

**Decisions:** implement `rmcp`'s `ServerHandler` manually (`list_tools`, `call_tool`) instead of macros, because tools come from the registry. Verify the exact signatures at docs.rs/rmcp/3.17.0. Action errors return as error results with `code` and `message`, without dropping the connection. Logs go to stderr only.

- [ ] **Step 1: Write tests** `mcp.rs` using the `rmcp` client spawning the real `sfe mcp`:
```rust
#[tokio::test] async fn tools_match_registry() { assert_eq!(tool_names, ["file_info", "find_by_name", "list_folder", "list_roots", "read_text"]); }
#[tokio::test] async fn disabled_by_default_explains_how_to_enable() { assert!(text.contains("Cài đặt")); assert!(is_error); }
#[tokio::test] async fn turning_off_takes_effect_without_restart() { /* reads ok, edit settings.json, call again */ assert!(is_error); }
#[tokio::test] async fn bad_arguments_keep_connection_alive() { /* invalid call then call list_roots */ assert!(ok); }
```
and `check.rs`: both built-in extensions and both built-in themes exit 0; a broken manifest exits 1 with all `issues`; both schema files in `docs/extending` match the output generated from `schemars`.
- [ ] **Step 2: Run** `cargo test -p sfe-cli`. Expected: FAIL. **Step 3: Implement** `mcp.rs`, `check.rs`, `main.rs`. **Step 4: Re-run.** Expected: PASS.
- [ ] **Step 5: Implement `SettingsPanel`** and tests: includes `ThemePicker`; AI toggle off by default; turning it on with no folders prompts "Choose at least one folder."; add and remove folders; "Copy MCP config" button copies `{ "mcpServers": { "smart-file-explorer": { "command": "<path to sfe.exe>", "args": ["mcp"] } } }`. Required sentence next to the toggle: "Allow AI to read the folders below. If your AI runs in the cloud, file contents it reads will leave this PC."
- [ ] **Step 6: Write documentation**, each file self-contained enough to hand to an AI:
  - `viewer.md`: folder structure, manifest, SDK API, sandbox limits, a complete working example viewing CSV as a table, and the check command
  - `theme.md`: meaning of the 18 tokens, contrast rules, check command
  - `ai.md`: how to enable, how to connect MCP, each tool, each error code and how to handle it
- [ ] **Step 7: Test the example in `viewer.md` verbatim:** copy it to a temp folder, run `sfe ext check`, open a CSV file in the app. Expected: renders as a table.
- [ ] **Step 8: Run the full suite**, in parallel: `cargo test --workspace`, `npm --prefix ui test -- --run`; then `node scripts/gate-scroll.mjs`, `node scripts/check-sandbox.mjs`. Expected: all pass, RAM still under 300 MB. Update `docs/gates/phase-1.md`.
- [ ] **Step 9: Commit** `feat: sfe CLI with MCP server, settings and extension docs`

---

## Subsequent Plans

Each item gets its own plan, written after the previous one finishes.

- **2. File browsing:** screens 1 and 4 UI, file operations via `IFileOperation`, undo log, folder watching, thumbnails, folder sizes, Ctrl K backed by `Registry`. Add a `propose_changes` action so AI proposes and the user approves.
- **3. Search:** name and content index, OCR, semantic search. Add a `search` action.
- **4. Cleanup and summarization:** screen 3, duplicate files, batch rename, summarization. PDF and Office viewers written as extensions.
