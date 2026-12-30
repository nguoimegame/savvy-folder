# Search files in the open folder: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use `- [ ]` checkboxes.

**Goal:** Ctrl K searches by name in the open folder and all levels below it, fast like Everything, without administrator privileges.
**Architecture:** `crates/core/src/search/` parses queries and scans names over the existing `Space` tree from Space map. `src-tauri` lets search sessions share the `rows`, `open_item`, `show_context_menu`… commands with folder sessions, so the file table and details pane are reused as-is. `ui/src/search/` adds the search box and status line.
**Tech Stack:** Rust 2024, Tauri 2, React 19, TypeScript, Vitest.
**Spec:** `docs/superpowers/specs/2026-12-25-folder-search-design.md`

## Prerequisites
Branch `feat/space-map` has completed plan `2026-12-25-space-map.md` and has been merged. Work on a new branch `feat/folder-search` created from it. This plan was written before Tasks 4 through 8 of Space map were finished; if the actual code differs from `space/watch.rs`, `src-tauri/src/space.rs`, or `mode` in `App.tsx` as described in that plan, update the Interfaces sections here before coding. Tasks 1 and 2 do not depend on Space map.

## Global Constraints
- In List view: do not read the tree, do not watch, and do not call `search_open`.
- At most one tree in RAM, shared by Space map and search. Space map numbers stay unchanged.
- UI text and errors are in Vietnamese. No new dependencies; call Win32 via `extern "system"`.
- React does not hold the full list and only sends `id`; resolving paths from `id` stays in Rust.
- The app does not write or delete user files on its own; do not download online-only cloud files.
- Read with at most 8 threads. 1 kb = 1024 bytes. Completed scan data is kept for 5 minutes after leaving search; incomplete scans are discarded.
- Targets (release, this machine): first results under 300 ms; query change on 2 million items under 50 ms, with `\` under 150 ms; additional RAM under 320 MB; idle RAM under 300 MB; List keeps first row under 100 ms, scroll p95 at most 20 ms.
- Commit after each task on `feat/folder-search`, staging only that task's files. Do not push.

## Review Focus
1. Opening search inside a junction under an already-read area: must read that folder, not report "no results". (Task 3)
2. Selected file is deleted or renamed in another app, then the user presses Enter or opens the menu: report "Item not found.", without touching any other file. (Task 3, 5)
3. Searching inside an already hidden folder such as `AppData`: items inside must not be treated as hidden because of `AppData`. (Task 4)
4. Rapidly pressing Ctrl K, Esc, Space map, Ctrl K: a late close command must not stop the tree used by the new screen. (Task 6)
5. Typing Vietnamese with an IME and editing continuously: final results always match the displayed text; Enter or Esc during IME composition does not open a file or close search. (Task 7, 8)

---

### Task 1: Refuse menu when items are in different folders
**Files:** Modify `crates/core/src/path.rs`, `crates/shell/src/menu.rs`, `src-tauri/src/commands.rs`; Test `crates/core/tests/odd_names.rs`, `crates/shell/tests/menu.rs`

**Interfaces — Produces:**
```rust
// path.rs
pub const MIXED_FOLDERS: &str = "Các mục đang chọn nằm ở nhiều thư mục. Chọn các mục trong cùng một thư mục để dùng menu.";
pub fn same_folder(paths: &[PathBuf]) -> bool; // compares parent folder, case-insensitive; 0 or 1 item returns true
```
- [ ] **Step 1: Write tests**
  - `same_folder_ignores_case`: `C:\a\1`, `c:\A\2` → true; `C:\a\1`, `C:\b\1` → false; `C:\1`, `C:\a\1` → false; `\\?\C:\a.\1`, `C:\a.\2` → true (compared after `plain`).
  - `rejects_items_from_different_folders` (shell): create `a\x.txt`, `b\x.txt`; `host().list(&[a, b])` → error `ErrorCode::Unsupported`, `message == MIXED_FOLDERS`; two files in the same folder still get a menu.
- [ ] **Step 2:** `cargo test -p sfe-core --test odd_names` and `cargo test -p sfe-shell --test menu` → FAIL.
- [ ] **Step 3:** Implement `same_folder`. Call it at the start of `context_menu` in `menu.rs` (before `SHParseDisplayName`) and in the `show_context_menu` command. Do not call it for `start_drag`: the `drag` 2.2 crate builds IDs from each file's full path so it does not mix them up; Task 9 will re-verify manually.
- [ ] **Step 4:** Re-run → PASS. Commit `fix(shell): refuse one menu for items in different folders`.

### Task 2: Search query
**Files:** Create `crates/core/src/search/mod.rs`, `crates/core/src/search/query.rs`; Modify `crates/core/src/lib.rs` (`pub mod search;`), `crates/core/src/win.rs`; Test `crates/core/tests/search_query.rs`

**Interfaces — Consumes:** `text::fold`. **Produces:**
```rust
pub struct Item<'a> {
    pub name: &'a str,                  // folded
    pub path: &'a dyn Fn() -> String,   // folded, relative to the search root, including the name; called only when needed
    pub size: u64, pub modified_ms: i64, pub folder: bool,
}
#[derive(Clone, PartialEq, Default)] pub struct Query;
impl Query {
    pub fn parse(text: &str, now_ms: i64) -> Result<Query, SfeError>; // error: ErrorCode::Invalid
    pub fn is_empty(&self) -> bool;
    pub fn matches(&self, item: &Item) -> bool;
    pub fn narrows(&self, older: &Query) -> bool;   // every item matching self is guaranteed to match older
    pub(crate) fn anchor(&self) -> Option<&str>;    // longest required name substring
}
// win.rs, in local machine time
pub(crate) fn local_midnight_ms(year: i32, month: u32, day: u32) -> Option<i64>; // None if the date does not exist
pub(crate) fn local_date(ms: i64) -> (i32, u32, u32);
```
A query is a list of AND-joined groups; each group is OR-joined clauses; each clause has a negation flag and one or more conditions (`file:abc` is two conditions).

- [ ] **Step 1: Write tests**, with `hit(query, name, size, age_days, folder) -> bool` and `NOW = 1_800_000_000_000`:
```rust
assert!(hit("ke hoach", "Hoạch định kế.docx", 1, 0, false));       // AND, any order
assert!(!hit("\"ke hoach\"", "Hoạch định kế.docx", 1, 0, false));
assert!(hit("\"ke hoach\"", "Kế hoạch 2026.docx", 1, 0, false));
assert!(hit(".doc|.pdf", "a.pdf", 1, 0, false));
assert!(hit("bao cao .doc | .pdf", "báo cáo.pdf", 1, 0, false));
assert!(!hit("bao cao .doc | .pdf", "khác.pdf", 1, 0, false));      // | binds tighter than whitespace
assert!(!hit("bao !nhap", "bao cao nháp.txt", 1, 0, false));
assert!(hit("*.jpg", "A.JPG", 1, 0, false) && !hit("*.jpg", "a.jpg.txt", 1, 0, false));
assert!(hit("anh?.png", "Ảnh1.png", 1, 0, false));
assert!(hit("ext:docx;pdf", "a.PDF", 1, 0, false) && !hit("ext:pdf", "a.pdf", 0, 0, true));
assert!(!hit("ext:gitignore", ".gitignore", 1, 0, false));          // same as Path::extension
assert!(hit("size:>10mb", "a", 10_485_761, 0, false) && !hit("size:>10mb", "a", 10_485_760, 0, false));
assert!(hit("size:1mb..5mb", "a", 1_048_576, 0, false) && hit("size:1mb..5mb", "a", 5_242_880, 0, false));
assert!(!hit("size:<1mb", "a", 0, 0, true) && !hit("!size:<1mb", "a", 0, 0, true)); // folders never match
assert!(hit("dm:7days", "a", 1, 6, false) && !hit("dm:7days", "a", 1, 8, false));
assert!(hit("file:", "a", 1, 0, false) && !hit("file:", "a", 0, 0, true));
assert!(hit("folder:abc", "abc", 0, 0, true) && !hit("folder:abc", "abc", 1, 0, false));
for unfinished in ["", " ", "|", "!", "size:", "size:>", "size:1mb..", "dm:", "ext:", "\""] {
    assert!(Query::parse(unfinished, NOW).unwrap().is_empty(), "{unfinished}");
}
assert!(hit("\"ke ho", "Kế hoạch.txt", 1, 0, false));               // unclosed quote: extends to end of query
for bad in ["size:abc", "size:5mb", "size:>5parsec", "dm:2026-13", "dm:2026-02-30", "abc:1", "a<b"] {
    assert_eq!(Query::parse(bad, NOW).unwrap_err().code, ErrorCode::Invalid, "{bad}");
}
```
  - `matches_paths`: `docs\ke` with path `docs\ke hoach.txt` → matches, with name `ke.txt` at `anh\ke.txt` → does not; `docs/ke` works like `docs\ke`; `docs\*.pdf` matches `docs\a.pdf` and `x\docs\a.pdf`; for queries without `\`, `path` must not be called (the test's `path` closure calls `panic!`).
  - `dates_use_local_days`: boundaries taken from `local_midnight_ms`: `dm:today` and `dm:yesterday` match at the first and last millisecond of the day; `dm:2026-12` includes 2026-12-01 00:00 and excludes 2027-01-01 00:00; `dm:>2026-01-15` starts from 2026-01-16, `dm:>=2026-01-15` from 2026-01-15, `dm:2026-01-01..2026-01-15` includes all of 2026-01-15.
  - `narrowing_is_safe`: for every pair among 25 sample queries (with `!`, `|`, wildcards, `size:`, `\`, extended substrings) and 200 deterministically generated names, whenever `new.narrows(old)`, every item matching `new` also matches `old`; specifically `"ke"`→`"ke h"` and `"ke"`→`"ke ext:pdf"` must be `true`, and `"!ke"`→`"!keo"` must be `false`.
- [ ] **Step 2:** `cargo test -p sfe-core --test search_query` → FAIL.
- [ ] **Step 3:** Implement `query.rs`. Rules:
  - `size:` requires `>`, `>=`, `<`, `<=`, or a range; units are b, kb, mb, gb, tb, defaulting to bytes when omitted. `dm:` accepts `today`, `yesterday`, `Ndays|weeks|months|years` (including singular forms; week = 7, month = 30, year = 365 days; counted back from `now_ms`), `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, with comparisons and ranges.
  - Patterns containing `\` match the full path or any suffix starting after a `\`; `*` can cross `\`.
  - `narrows` is only `true` when each old group has a new group at the same position that equals it, or both are a single positive clause containing one name substring where the new substring contains the old one; extra groups appended at the end are allowed.
  - Error: `Unrecognized filter "{token}". Example: ke hoach ext:docx size:>1mb dm:7days`.
- [ ] **Step 4:** Re-run → PASS. Commit `feat(core): Everything-style name query`.

### Task 3: Remember hidden files, links, and cloud files in the tree
**Files:** Modify `crates/core/src/space/{tree,scan,watch,layout,mod}.rs`; Test `crates/core/tests/{space_scan,space_watch,space_tiles}.rs`, unit tests in `tree.rs`

**Interfaces — Produces** (`tree`, `Tree`, `Node`, `ROOT`, `Space::lock` changed to `pub(crate)`):
```rust
pub(crate) const HIDDEN: u8 = 4; pub(crate) const LINK: u8 = 8;
pub(crate) const CLOUD: u8 = 16; pub(crate) const GONE: u8 = 32;
impl Tree {
    pub(crate) fn children(&self, id: u32) -> impl Iterator<Item = u32>;     // skips LINK, for Space map and `child`
    pub(crate) fn all_children(&self, id: u32) -> impl Iterator<Item = u32>; // includes LINK, for diffing during watch
    pub(crate) fn disk_size(&self, id: u32) -> u64;                          // 0 for CLOUD; Space map and SpaceRow use this value
}
```
Invariants for Tasks 4 and 5: `id` is never reused, children always have a larger ID than their parent, and the name of an `id` never changes. When an item is deleted or renamed (including case-only renames), it and everything inside it are marked `GONE`, and the new name gets a new `id`. `path_of` and `row` return `None` for `GONE`.

- [ ] **Step 1: Write tests**
  - `links_are_kept_but_not_entered`: junction inside a folder → tree has a `LINK | DIR` node with no children; root total `size` and `files` are unchanged; `tiles` has no tile for it.
  - `a_path_through_a_link_is_not_found`: `find(junction)` and `find(junction\con)` → `None`, so the caller runs a fresh scan.
  - `cloud_files_keep_their_size` (hand-built `Tree`): 500-byte `CLOUD` file → `node.size == 500`, `disk_size == 0`, `SpaceRow.size == 0`, parent total does not increase.
  - `hidden_is_remembered`: `attrib +h` on a file → has `HIDDEN`.
  - `renamed_items_get_a_new_id`: rename `a.txt` to `A.TXT`, then rename its parent folder → `path_of` for the old `id` is `None` both times, and the new `id` is greater than every previous `id`.
- [ ] **Step 2:** `cargo test -p sfe-core space` → new tests FAIL.
- [ ] **Step 3:** Update the code. `Node` stays at most 40 bytes.
- [ ] **Step 4:** `cargo test -p sfe-core` → PASS, all existing Space map tests keep their expected values. Commit `feat(core): remember hidden, linked and cloud items in the tree`.

### Task 4: Name index
**Files:** Create `crates/core/src/search/index.rs`; Modify `search/mod.rs`; unit tests in `index.rs`

**Interfaces — Consumes:** `Query`, `Item`, `Tree` and its flags, `listing::SortKey`, `text::{fold, sort_key}`. **Produces:**
```rust
pub(crate) struct Index;
impl Index {
    pub(crate) fn new() -> Self;
    /// Adds up to `limit` missing nodes; returns the number of remaining nodes.
    pub(crate) fn extend(&mut self, tree: &Tree, limit: usize) -> usize;
    /// Changes the search scope folder and recomputes the "in scope", "hidden", and "gone" flags for all nodes.
    pub(crate) fn mark(&mut self, tree: &Tree, scope: u32);
    pub(crate) fn len(&self) -> usize;
    /// Matching items in `id` order: (visible, hidden). `among` filters previous results; `None` scans all nodes from `from`.
    pub(crate) fn search(&self, tree: &Tree, query: &Query, from: u32, among: Option<&[u32]>) -> (Vec<u32>, Vec<u32>);
    /// Precomputes the sort order of one column for the whole tree; call `forget_orders` when the tree changes.
    pub(crate) fn prepare_order(&mut self, tree: &Tree, key: SortKey);
    pub(crate) fn forget_orders(&mut self);
    pub(crate) fn sort(&self, tree: &Tree, ids: &mut Vec<u32>, key: SortKey, desc: bool);
    /// Containing folder relative to the search scope; "" if directly inside the scope.
    pub(crate) fn folder_of(&self, tree: &Tree, id: u32) -> String;
}
```
- [ ] **Step 1: Write tests** on a hand-built `Tree`
  - `finds_names_at_every_level`; the search scope folder itself is excluded from results; changing `scope` to a subfolder keeps only items inside it; `GONE` items are excluded.
  - `hidden_is_relative_to_the_scope`: `AppData(hidden)\x\a.txt`: searching from root → `a.txt` is in the hidden group; searching from `AppData` → visible group; `.git(hidden)\b` inside it stays hidden.
  - `odd_names_are_safe`: NFD name `Ke\u{302}\u{301} hoa\u{323}ch`, emoji, unpaired UTF-16 `[0xD800]`, 255-character name → `ke hoach` finds the first name, no panic; query must not match across two adjacent names (`ab`, `cd` with query `bc` → 0).
  - `extending_in_steps_gives_the_same_answer`: extending 7 nodes at a time vs. all at once yields the same results; `search` with `among` matches searching from scratch for every `narrows` pair.
  - `sorts_like_the_folder_list`: same 200 names, dates, and sizes compared against `Listing` on a real folder, across all 3 columns and both directions, with and without `prepare_order` → name order matches.
- [ ] **Step 2:** `cargo test -p sfe-core search::index` → FAIL.
- [ ] **Step 3:** Implement:
  - Folded names live in a single `String`, separated by `\0`, with a `Vec<u32>` of end offsets; the array index is `id`. Each node's flags take one byte. Pure-ASCII names take a fast path without NFD normalization.
  - `search`: split `id` evenly across `available_parallelism().min(8)` threads using `std::thread::scope`. When `anchor` is present and `among` is `None`, run a single `match_indices` pass over the slice and map hits back to `id`, calling `matches` only on hits; otherwise check each item.
  - `sort`: if a precomputed order exists and there are more than 50,000 items, mark a bitmap and walk that order; otherwise compute keys and sort directly. Folders always come first. Sort keys for the whole tree share one buffer that is freed right after `prepare_order`.
- [ ] **Step 4:** Re-run → PASS.
- [ ] **Step 5:** Add an `#[ignore] two_million_names` test in `index.rs`: 2-million-item tree generated in RAM (20 items per folder, names 12 to 40 characters long, one-third accented); print and assert: `ke`, `hoach`, `e`, `*.pdf`, `ext:pdf size:>1mb`, `file:` are all under 50 ms including sorting by name; `docs\ke` under 150 ms; combined `capacity` of tree and index under 320 MB. Take the median of 5 runs per query.
  Run: `cargo test -p sfe-core --release two_million_names -- --ignored --nocapture` → PASS. If targets are missed, stop and report the numbers to the user without relaxing targets. Commit `feat(core): in-memory name index`.

### Task 5: Search session
**Files:** Create `crates/core/src/search/session.rs`; Modify `search/mod.rs`, `space/scan.rs` (`index: Mutex<Option<Index>>` field in `Space`), `listing.rs` (add `folder: Option<String>` to `Row`, set to `None` in List); Test `crates/core/tests/search_session.rs`

**Interfaces — Consumes:** `Space::{subscribe, find, path_of, is_complete, finished_ms, stop}`, `SpaceEvent`, `Index`, `Query`, `listing::{Page, Row, SortKey}`. **Produces:**
```rust
#[serde(rename_all = "camelCase", default)]
pub struct SearchView { pub query: String, pub key: SortKey, pub desc: bool, pub show_hidden: bool }
#[serde(rename_all = "camelCase")] pub enum Phase { Reading, Done, Stopped }
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SearchEvent {
    Status { version: u64, total: u32, hidden: u32, read: u64, unreadable: u32, phase: Phase, stale: bool, finished_ms: Option<i64> },
    Failed { error: SfeError },
}
pub struct Search;
impl Search {
    /// If `view.query` has invalid syntax, treat it as empty; only `set_view` reports errors.
    pub fn open(space: Arc<Space>, scope: u32, view: SearchView, on_event: impl Fn(SearchEvent) + Send + Sync + 'static) -> Arc<Search>;
    pub fn set_view(&self, view: SearchView) -> Result<u64, SfeError>; // keeps previous results on error
    pub fn page(&self, start: u32, len: u32) -> Page;
    pub fn ids_in(&self, start: u32, end: u32) -> Vec<u32>;
    pub fn visible(&self, ids: &[u32]) -> Vec<u32>;
    pub fn names_of(&self, ids: &[u32]) -> Vec<String>;
    pub fn path_of(&self, id: u32) -> Option<PathBuf>;
    pub fn space(&self) -> &Arc<Space>;
    pub fn close(&self); // stops its own thread without touching Space
}
```
In search, `Row.size` is the real size, including cloud files; `cloud_only` follows the `CLOUD` flag. `read` is the number of nodes inside the search scope.

- [ ] **Step 1: Write tests** in a temp folder, helper `wait(rx, |status| …)` up to 5 seconds
  - `results_arrive_then_finish`: `Done` with the exact `total`; `row.folder` is `Docs\Quý 1`; empty query → `total == 0` while `read` still increases.
  - `a_bad_query_keeps_the_results`: `set_view("size:abc")` → `Invalid`, `page` unchanged.
  - `hidden_matches_are_counted`: `show_hidden == false` → `hidden == 1`; turning it on → `hidden == 0`, `total` increases by 1.
  - `changes_show_up`: adding a matching file → `total` increases, existing item `id`s stay the same; deleting a file → `path_of(id)` is `None`, `visible(&[id])` is empty.
  - `searches_only_inside_the_scope`: root tree, `scope` is a subfolder.
  - `reopening_reuses_the_index`: opening a second session on the same `Space` → first event is already `Done`.
  - `close_is_final`: adding a file after `close()` → no events for 1 second.
  - `stop_reports_stopped`; watch buffer overflow (`SpaceEvent::Stale`) → `stale == true`; root deleted → `Failed`.
- [ ] **Step 2:** `cargo test -p sfe-core --test search_session` → FAIL.
- [ ] **Step 3:** Implement `session.rs`. The `Space` listener only wakes the dedicated thread and does no work itself. On each pass, the dedicated thread runs `extend` in chunks of 16,384 nodes to avoid holding the tree lock for long, searches the new slice, sorts, and emits `Status`. The first pass runs immediately; subsequent passes are spaced by `max(250 ms, 4 × previous pass duration)` so a query matching millions of items does not slow down scanning. When `Done`, run `prepare_order` for the active column. `Changed` → `extend`, `mark`, `forget_orders`, re-search from scratch. `set_view` narrows in place when `narrows` holds on the same tree version; changing only the sort column just re-sorts.
- [ ] **Step 4:** Re-run 5 times in a row → all 5 PASS. Commit `feat(core): live search session`.

### Task 6: Tauri commands
**Files:** Create `src-tauri/src/search.rs`; Modify `src-tauri/src/{commands,space,main}.rs`; unit tests in `search.rs`, `space.rs`

**Interfaces — Consumes:** `Search`, `Spaces` and Space map's open/close sequence numbering, `same_folder`. **Produces:**
```rust
pub enum Source { Folder(Arc<Listing>), Found(Arc<Search>) } // page, path_of, ids_in, visible, names_of; ids_of returns empty for Found
#[serde(rename_all = "camelCase")]
pub struct SearchOpened { session: u32, reused: bool, gap: bool }
search_open(path: String, force: bool, view: SearchView, on_event: Channel<SearchEvent>) -> SearchOpened
search_set_view(session: u32, view: SearchView) -> u64
search_stop(session: u32) -> ()
close_dir(session)   // for Found: Search::close then release the tree like space_close
```
`rows`, `row_path`, `ids_in`, `visible_ids`, `names_of`, `open_item`, `show_context_menu`, `start_drag`, and `read_range` accept both session kinds. `open_dir` only closes the previous `Folder` session; `search_open` only closes the previous `Found` session. After a menu returns `Invoked` on `Found`: call `Space::refresh` for each `id`.

- [ ] **Step 1: Write tests**
  - `search_and_map_share_one_tree`: open Space map, then `search_open` on the same folder and a subfolder → same `Arc<Space>`, `reused == true`; same in reverse from search to Space map; `force` → new tree, query preserved.
  - `a_late_close_does_not_stop_the_new_screen`: assign sequence numbers to closing session 1 then opening session 2, execute in reverse order → tree is still watched (adding a file emits an event); repeat 20 rounds of search, close, Space map, close.
  - `keeps_a_finished_tree_only`: close after reading finishes, reopen before `keep` → `reused`, `gap`; after `keep` (100 ms in tests) → tree is dropped (`Weak::upgrade` is `None`); closing while still reading → dropped immediately.
  - `opening_a_folder_keeps_the_search`: `open_dir` while a `Found` session exists → `Found` session remains usable, and vice versa.
  - `menu_needs_one_folder`: select two `x.txt` files in different folders → `Unsupported` with `MIXED_FOLDERS`; name `note.txt.` → `Unsupported` as before; `GONE` `id` → `NotFound`.
- [ ] **Step 2:** `cargo test -p smart-file-explorer` → FAIL.
- [ ] **Step 3:** Implement the code and register the 3 commands in `main.rs`.
- [ ] **Step 4:** `cargo test --workspace` → PASS. Commit `feat(app): search commands on the shared tree`.

### Task 7: Load results in the UI
**Files:** Create `ui/src/listing/usePages.ts`, `ui/src/search/useSearch.ts`; Modify `ui/src/listing/useListing.ts`, `ui/src/ipc.ts`, `ui/src/listing/fakeIpc.ts`; Test `ui/src/search/useSearch.test.tsx`

**Interfaces — Produces:**
```ts
// ipc.ts
interface SearchView { query: string; key: SortKey; desc: boolean; showHidden: boolean }
type SearchStatus = { version: number; total: number; hidden: number; read: number; unreadable: number;
  phase: "reading" | "done" | "stopped"; stale: boolean; finishedMs: number | null };
type SearchEvent = ({ type: "status" } & SearchStatus) | { type: "failed"; error: SfeError };
interface SearchOpened { session: number; reused: boolean; gap: boolean }
searchOpen(path: string, force: boolean, view: SearchView, onEvent: (e: SearchEvent) => void): Promise<SearchOpened>;
searchSetView(session: number, view: SearchView): Promise<number>;
searchStop(session: number): Promise<void>;
// Row adds: folder?: string | null
// useSearch.ts; path is undefined when not searching: calls no commands
interface SearchApi extends ListingApi { status?: SearchStatus; opened?: SearchOpened; queryError?: string; stop(): void }
function useSearch(ipc: Ipc, path: string | undefined, view: SearchView): SearchApi;
```
`usePages` is the paging, retry, and stale-response-dropping logic extracted from `useListing`; `useListing` keeps its existing signature and behavior. Search's `reload()` reopens with `force = true`.

- [ ] **Step 1: Write tests**
  - `does not call commands when not searching`: empty `path` → `searchOpen` called 0 times.
  - `only sends the latest query`: hold the `searchSetView` response, type `k`, `ke`, `ke h`, `ke ho` → exactly 2 calls: `k` and `ke ho`; displayed rows belong to `ke ho`.
  - `bad query keeps results`: `searchSetView` errors with `Invalid` → `queryError` is populated, old rows remain; typing a valid query again → `queryError` clears.
  - `leaving search`: `closeDir` is called once, even if `searchOpen` resolves after leaving; late events are ignored.
  - `reload`: `searchOpen` called with `force === true` and the current query.
- [ ] **Step 2:** `npx vitest --run src/search` in `ui` → FAIL.
- [ ] **Step 3:** Implement the code. For `setView` on both screens: keep at most one request in flight, remembering only the latest query while waiting.
- [ ] **Step 4:** `npx vitest --run` → PASS, existing `useListing` tests untouched. Commit `feat(ui): paged search results`.

### Task 8: Search box and results screen
**Files:** Create `ui/src/search/{SearchBox,SearchStatus,SearchHints}.tsx`; Modify `ui/src/{App.tsx,app.css}`, `ui/src/nav/{TopBar.tsx,useHistory.ts}`, `ui/src/listing/FileTable.tsx`; Test `ui/src/App.search.test.tsx`

**Interfaces — Consumes:** `useSearch`. **Produces:**
```ts
// useHistory: each entry is a Place; push, back, forward work as before
interface Place { path: string; search?: { query: string; top?: number; id?: number } }
update(search: Place["search"]): void;   // updates current entry without adding a Back step
// FileTable adds
showFolder?: boolean; onReveal?(row: Row): void;
// SearchBox
interface SearchBoxProps { folder: string; query: string; error?: string; focusRequest: number;
  onQuery(q: string): void; onDown(): void; onClose(): void }
```
Search is active when `place.search` is defined. App selects `rows = place.search ? found : listing`, while selection, context menu, drag, and details pane reuse the existing code.

- [ ] **Step 1: Write tests**
  - `List does not search`: open app, navigate, filter, F5 → `searchOpen` called 0 times.
  - `Ctrl K opens search`: `searchOpen` with the open path, focus in the "Search in x" box; the Search button does the same; empty box → shows `ext:docx` hint and no rows.
  - `Esc`: closes search, `closeDir` called once, returns to List; when Settings is open, closes only Settings; when editing the address, cancels only address editing; does nothing while `isComposing` (same for Enter).
  - `open folder then Back`: double-click a folder in results → `openDir` that folder; Back → `searchOpen` with the same path and query; if `reused`, scrolls back to `top` and reselects `id`, otherwise selects nothing.
  - `open file location`: clicking the Folder cell and pressing Ctrl Enter → navigates to the parent folder with the file selected.
  - `down arrow from search box`: selects the first result; Enter opens it.
  - `menu`: when `showContextMenu` returns `invoked` during search → `openDir` and `searchOpen` are not called again; `MIXED_FOLDERS` error appears in the status bar.
  - `F5` during search → `searchOpen` with `force`; `Ctrl F` → focuses the search box; List, Space map → leaves search; Ctrl K in Space map → searches the folder Space map is viewing.
  - `status`: each string in Step 3; clicking Stop calls `searchStop`; clicking Show enables showing hidden files.
- [ ] **Step 2:** `npx vitest --run src/App.search.test.tsx` → FAIL.
- [ ] **Step 3:** Implement the code. The search box replaces the filter box; query errors appear directly below the box (`role="alert"`). Columns: Name, Folder, Date modified, Type, Size; below 760 px hide date and type. The Folder cell is a button, displaying `.` for the search root. Strings:
  - Reading: `Reading… {read} items, {total} results` + `Stop` button
  - Done: `{total} results in {read} items`; append ` and {hidden} hidden items` + `Show` button; append `, {n} unreadable folders`
  - Stopped: `Stopped, results may be incomplete. {total} results`
  - `gap`: `Read at {HH:mm}, press F5 to refresh`; `stale`: `May be outdated, press F5 to refresh`
  - No rows: `No items match “{query}”`, while reading `Reading, no matching items yet`
  - Folder read error: message with `Retry` and `Up to parent folder` buttons
- [ ] **Step 4:** `npx vitest --run` and `npm run build` → PASS. Commit `feat(ui): search inside the open folder`.

### Task 9: Measure and verify for real
**Files:** Create `scripts/gate-search.mjs`; Modify `docs/superpowers/specs/2026-12-25-folder-search-design.md`
- [ ] **Step 1:** Write `gate-search.mjs` following `gate-scroll.mjs`, on the 100k sample folder: Ctrl K, type `bao cao`, measure time to first result row (under 300 ms); once reading finishes, type additional characters one by one and measure median latency from keypress to row update (print only, no threshold); Esc, wait 5 minutes 10 seconds, RAM under 300 MB. Flag `--no-idle` skips the wait during dry runs.
- [ ] **Step 2:** Run `cargo test --workspace` and `npx vitest --run` (in `ui`) in parallel → PASS. Then run `npm run build` and the release build.
- [ ] **Step 3:** Run sequentially with no other heavy workload so measurements are reliable: `two_million_names`, `gate-scroll.mjs`, `gate-space.mjs`, `gate-search.mjs`, `check-sandbox.mjs` → all pass.
- [ ] **Step 4:** In the real app: search in Downloads and `D:\WorkSpace`, record full read time (under 3 seconds, under 20 seconds) and peak RAM; open a file, open file location, Back, F5, Stop; type an accented query using a Vietnamese IME; search in a OneDrive folder if present and confirm online-only files are not downloaded; check light and dark themes.
- [ ] **Step 5:** With sample files in a temp folder: select two `x.txt` files in two folders, right-click → no menu, reason shown. Dragging those two files into File Explorer requires manual mouse input by the user: both copies must have the right contents. If not, make `start_drag` reject them using `same_folder`.
- [ ] **Step 6:** Record actual measurements and any untested items in the spec, and send screenshots. Commit `docs: folder search measurements`.
