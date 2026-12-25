# Thao tác file: kế hoạch làm

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Đổi tên, tạo mới, chép, cắt, dán, xóa và hoàn tác ngay trong app.

**Architecture:** Kiểu dữ liệu, nhật ký, clipboard là Rust thuần trong `sfe-core`. Mỗi lệnh chạy `IFileOperation` trong một tiến trình `sfe-shell-host.exe --op` mới, trả về danh sách việc đã làm xong; app giữ nhật ký trong bộ nhớ và dựng lệnh ngược khi hoàn tác. Giao diện chỉ gửi `id`.

**Tech Stack:** Rust 2024, `windows` 0.62, Tauri 2, React 19, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-25-file-operations-design.md`

## Global Constraints

- Làm trên nhánh `feat/file-operations` tách từ `main` (95a09c9 hoặc mới hơn), trong worktree riêng. Chép spec và kế hoạch này vào nhánh ở commit đầu.
- Không thêm gói phụ thuộc mới (được thêm feature của `windows` và `windows::core::implement`).
- Chữ giao diện và thông báo lỗi bằng tiếng Việt, chú thích code theo lối hiện có.
- Xóa luôn vào Thùng rác; Windows phải hỏi trước mọi lần xóa vĩnh viễn (`FOF_WANTNUKEWARNING`). `Shift Delete` không làm gì.
- Hoàn tác không bao giờ xóa vĩnh viễn. Nhật ký tối đa 50 lệnh, chỉ trong bộ nhớ.
- Giao diện chỉ gửi `id`; mục bị lọc hoặc ẩn không nhận lệnh; tên mơ hồ (`refuse_ambiguous`) bị từ chối.
- Test Rust chỉ đụng file trong `tempfile::tempdir()`; dọn những gì đã đưa vào Thùng rác.
- Mở app và duyệt không chậm đi: dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms.

## Review Focus

1. Giữ phím `Ctrl V` hay `Delete`: chỉ một lệnh chạy (Task 7).
2. Danh sách vừa đọc lại nên `id` cũ: báo "Không tìm thấy mục này.", không bao giờ chạy vào file khác (Task 5).
3. Đổi tên chỉ khác hoa thường (`a.txt` thành `A.txt`): làm được, không báo trùng (Task 3).
4. Bấm `Ctrl Z` hai lần liền: mỗi mục nhật ký chỉ dùng một lần (Task 2).
5. Clipboard đang giữ chữ, ảnh, hoặc đường dẫn đã mất: báo "Không có gì để dán" hoặc lỗi của Windows, không sập (Task 4, 5).

## File

| File | Việc |
|---|---|
| `crates/core/src/fileop/mod.rs` (mới) | `FileOp`, `Done`, `Report`, `check_name`, `free_name`, `plan_paste` |
| `crates/core/src/fileop/journal.rs` (mới) | `Stamp`, `Journal`, `plan_undo` |
| `crates/core/src/clipboard.rs` (mới) | Đọc, ghi file trên clipboard |
| `crates/shell/src/ops.rs` (mới) | Chạy `IFileOperation` và ghi nhận việc đã xong |
| `crates/shell/src/{main,lib,menu}.rs` | Chế độ `--op`, `run_op`, nhận lại lệnh menu |
| `src-tauri/src/fileops.rs` (mới) | Lệnh Tauri và nhật ký |
| `ui/src/ops/{useFileOps.ts,CommandBar.tsx,BlankMenu.tsx}` (mới) | Thanh lệnh, menu vùng trống, gọi lệnh |
| `ui/src/{App.tsx,ipc.ts,listing/FileTable.tsx,listing/fakeIpc.ts,space/SpaceMap.tsx,app.css}` | Nối vào màn hình |

---

### Task 1: Kiểu lệnh và luật đặt tên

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
    Deleted { from: PathBuf, bin: Option<PathBuf> }, // None: đã xóa vĩnh viễn
}
pub struct Report { pub done: Vec<Done>, pub aborted: bool, pub error: Option<SfeError> }
pub fn check_name(name: &str) -> Result<(), SfeError>;
pub fn free_name(dir: &Path, base: &str, ext: &str) -> String; // "Thư mục mới", "Thư mục mới (2)"
pub fn plan_paste(paths: Vec<PathBuf>, dest: &Path, cut: bool) -> Vec<FileOp>;
```
Mọi `PathBuf` đi qua JSON dưới dạng mã UTF-16 (`Vec<u16>`, `#[serde(with = ...)]`), vì serde từ chối tên không phải Unicode.
`Stamp` định nghĩa ở Task 2; Task 1 khai báo trước trong `journal.rs`.

- [ ] **Step 1: Viết test**
```rust
#[test] fn names_windows_refuses() {
    for bad in ["", "  ", ".", "..", "a\\b", "a/b", "a:b", "a*", "a?", "a\"", "a<", "a>", "a|", "a.", "a ", "con", "NUL"] {
        assert!(check_name(bad).is_err(), "{bad:?}");
    }
    for good in ["a", ".gitignore", "báo cáo (2).docx"] { assert!(check_name(good).is_ok(), "{good}"); }
}
#[test] fn free_name_counts_up() { /* tạo "Tệp mới.txt" -> free_name(dir, "Tệp mới", ".txt") == "Tệp mới (2).txt" */ }
#[test] fn paste_splits_same_folder_items() {
    // cut: mục đã ở dest bị bỏ, mục khác thành một Move.
    // copy: mục ở dest -> Copy{keep_both: true}, mục khác -> Copy{keep_both: false}.
    // so thư mục cha không phân biệt hoa thường.
}
#[test] fn wire_keeps_non_unicode_names() { /* OsString::from_wide(&[0x61, 0xD800]) đi qua serde_json rồi bằng lại */ }
```
- [ ] **Step 2:** `cargo test -p sfe-core --test fileop` — FAIL (chưa có module).
- [ ] **Step 3:** Viết module; `check_name` dùng lại danh sách thiết bị của `core::path`.
- [ ] **Step 4:** Chạy lại — PASS.
- [ ] **Step 5:** Commit `feat(core): file operation types and naming rules`.

### Task 2: Nhật ký và cách hoàn tác

**Files:** Create `crates/core/src/fileop/journal.rs`; Test `crates/core/tests/journal.rs`

**Interfaces — Consumes:** `FileOp`, `Done`. **Produces:**
```rust
pub struct Stamp { pub dir: bool, pub size: u64, pub modified: u64, pub digest: u64 }
pub fn stamp(path: &Path) -> std::io::Result<Stamp>;
// file: size + modified, digest 0. Thư mục: size = modified = 0, digest = băm (đường dẫn tương đối, size, modified) mọi mục con.
#[derive(Default)] pub struct Journal { /* Vec<Vec<Done>> */ }
impl Journal { pub fn push(&mut self, done: Vec<Done>); pub fn pop(&mut self) -> Option<Vec<Done>>; }
pub struct Undo { pub ops: Vec<FileOp>, pub skipped: u32, pub overwritten: u32, pub permanent: u32 }
pub fn plan_undo(done: &[Done]) -> Undo;
```
Luật của `plan_undo`: `Renamed` → `Rename`; `Created`, `Copied` → gộp một `Delete`; `Moved` → `Move` về cha cũ với tên cũ; `Deleted{bin: Some}` → `Move` từ `bin` về cha và tên cũ; `bin: None` → `permanent += 1`. `replaced` → `overwritten += 1`, không đụng. Đích không còn hoặc `stamp` khác → `skipped += 1`. Mục nằm trong một thư mục đã có mục cha (không `replaced`) trong cùng nhật ký thì bỏ. `push` bỏ qua danh sách rỗng và giữ 50 mục mới nhất.

- [ ] **Step 1: Viết test**, mỗi luật một test trên thư mục tạm: `undo_rename`, `undo_copy_deletes_only_new_copies`, `skips_changed_file` (ghi thêm vào file sau khi lấy stamp → `skipped == 1`, `ops` rỗng), `skips_copied_folder_that_gained_items`, `skips_missing_target`, `replaced_is_counted_not_touched`, `nested_entries_collapse_into_parent`, `permanent_delete_is_reported`, `journal_keeps_50_newest`, `pop_returns_each_entry_once`.
- [ ] **Step 2:** `cargo test -p sfe-core --test journal` — FAIL.
- [ ] **Step 3:** Viết module.
- [ ] **Step 4:** Chạy lại — PASS.
- [ ] **Step 5:** Commit `feat(core): undo journal`.

### Task 3: Chạy `IFileOperation` trong tiến trình phụ

**Files:** Create `crates/shell/src/ops.rs`; Modify `crates/shell/src/{main,lib}.rs`, `crates/shell/Cargo.toml`; Test `crates/shell/tests/ops.rs`

**Interfaces — Produces:**
```rust
pub struct OpRequest { pub ops: Vec<FileOp>, pub owner: isize, pub recycle_only: bool, pub silent: bool }
/// Khởi động `sfe-shell-host.exe --op`, ghi một dòng JSON, đọc một dòng `Report`. Không tự thử lại.
pub fn run_op(exe: &Path, request: &OpRequest) -> Result<Report, SfeError>;
```
Quyết định:
- STA, `OleInitialize`; một `IFileOperation` cho mỗi `FileOp`, chạy lần lượt, dừng khi một cái bị hủy.
- Cờ: `FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING`; `keep_both` thêm `FOF_RENAMEONCOLLISION`; `silent` thêm `FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI` (chỉ test dùng).
- Việc đã xong lấy từ `IFileOperationProgressSink` (`#[implement]`), chỉ ghi khi `hrDelete`/`hrCopy`/... thành công; `replaced` = ở hàm `Pre*` đích đã có và đường dẫn cuối đúng là đích đó.
- `recycle_only`: `PreDeleteItem` trả lỗi khi `dwFlags` thiếu `TSF_DELETE_RECYCLE_IF_POSSIBLE`.
- `Rename` và `NewFolder`/`NewFile` kiểm `check_name` và đích đã tồn tại (không tính chính nó khi chỉ đổi hoa thường) rồi trả lỗi "Đã có mục tên này.", không để Windows hỏi ghi đè.
- `run_op` gọi `AllowSetForegroundWindow` cho tiến trình con; hộp thoại lấy `owner` làm cửa sổ chủ.

- [ ] **Step 1: Viết test** (đều `silent: true`, qua `run_op` với `CARGO_BIN_EXE_sfe-shell-host`):
  `renames_and_reports`, `rename_to_existing_name_fails_and_keeps_both`, `rename_case_only` (`a.txt` → `A.txt`), `creates_folder_and_file`,
  `copy_keep_both_reports_the_new_name`, `copy_over_existing_marks_replaced`,
  `merging_folder_undo_keeps_preexisting_files` (chép `a/` vào đích đã có `a/cu.txt`, `plan_undo` rồi chạy, `cu.txt` còn),
  `move_reports_from_and_to`,
  `delete_reports_bin_path_and_restore_leaves_no_ghost` (xóa, `plan_undo`, chạy; file về chỗ cũ và Thùng rác không còn mục nào trỏ tới đường dẫn đó).
- [ ] **Step 2:** `cargo test -p sfe-shell --test ops` — FAIL.
- [ ] **Step 3:** Viết `ops.rs`, nhánh `--op` trong `main.rs`, `run_op` trong `lib.rs`.
  Nếu test "no ghost" hỏng khi di chuyển thẳng file `$R`: lấy mục tương ứng trong `FOLDERID_RecycleBinFolder` và gọi verb `undelete`.
- [ ] **Step 4:** Chạy lại — PASS.
- [ ] **Step 5:** Commit `feat(shell): file operations in a helper process`.

### Task 4: Clipboard

**Files:** Create `crates/core/src/clipboard.rs`; Modify `crates/core/src/lib.rs`

**Interfaces — Produces:**
```rust
pub fn write(paths: &[PathBuf], cut: bool) -> Result<(), SfeError>; // CF_HDROP + "Preferred DropEffect" (2 = cắt, 5 = chép)
pub fn read() -> Option<(Vec<PathBuf>, bool)>;                      // None khi không có CF_HDROP
pub fn clear() -> Result<(), SfeError>;
```
Khai báo `extern "system"` như `places.rs`. Tách `encode(paths) -> Vec<u8>` và `decode(&[u8]) -> Option<Vec<PathBuf>>` (khối `DROPFILES`, UTF-16) để test không đụng clipboard.

- [ ] **Step 1: Viết test** trong module: `encode_decode_round_trip` (tên tiếng Việt, hai đường dẫn), `decode_rejects_truncated_bytes` (mọi độ dài cắt ngắn đều không panic), và `#[ignore] clipboard_round_trip`.
- [ ] **Step 2:** `cargo test -p sfe-core clipboard` — FAIL.
- [ ] **Step 3:** Viết module.
- [ ] **Step 4:** Chạy lại — PASS; chạy tay `-- --ignored` một lần.
- [ ] **Step 5:** Commit `feat(core): file clipboard`.

### Task 5: Lệnh Tauri

**Files:** Create `src-tauri/src/fileops.rs`; Modify `src-tauri/src/{main,commands,space}.rs`, `crates/core/src/listing.rs` (thêm `pub fn dir(&self) -> &Path`)

**Interfaces — Produces** (tên lệnh Tauri, tham số):
```
file_delete(session, ids)            space_delete(session, id)
file_clipboard(session, ids, cut)    space_clipboard(session, id, cut)
file_rename(session, id, name)       file_new(session, folder: bool)
file_paste(session)                  file_paste_into(session, id)
file_undo()
```
Trừ hai lệnh clipboard (trả `()`), đều trả:
```rust
#[serde(rename_all = "camelCase")]
pub struct OpSummary { pub message: String, pub names: Vec<String>, pub undoable: bool }
```
- `names`: tên các mục mới nằm trong thư mục đích, để giao diện chọn. `message`: "Đã xóa 2 mục", "Đã chép 1 mục", "N mục đã ghi đè không khôi phục được", "Bỏ qua N mục đã thay đổi", "Đã xóa vĩnh viễn, không hoàn tác được", "Không có gì để dán", "Không còn gì để hoàn tác".
- Đường dẫn lấy bằng `Sessions::shell_paths`; bản đồ bằng `Spaces::target`. Dán cần phiên thư mục (`Sessions::folder`); kết quả tìm kiếm bị từ chối.
- Dán cắt thành công (không `aborted`, không lỗi) thì `clipboard::clear()`.
- Mọi lệnh chạy trong `blocking`; khóa nhật ký không được giữ khi đang chạy lệnh. Sau lệnh: kết quả tìm kiếm và bản đồ gọi `refresh(id)` như `show_context_menu`.
- `Report` vẫn được ghi nhật ký khi `aborted` hoặc có `error`.
- `file_undo` chạy với `recycle_only: true`, các lệnh khác `false`; kết quả của chính việc hoàn tác không ghi vào nhật ký.

- [ ] **Step 1: Viết test** trong `fileops.rs` (phần thuần: `fn run(journal, ops, runner)` nhận runner giả): `stale_id_is_not_found` (phiên đã đóng và `id` đã lọc → lỗi "Không tìm thấy mục này.", runner không được gọi), `partial_report_is_journaled`, `summary_texts`, `paste_with_empty_clipboard_does_nothing`, `paste_refused_on_search_session`.
- [ ] **Step 2:** `cargo test -p smart-file-explorer fileops` — FAIL.
- [ ] **Step 3:** Viết module, đăng ký lệnh trong `main.rs`; `owner` lấy từ HWND cửa sổ chính.
- [ ] **Step 4:** `cargo test --workspace` — PASS.
- [ ] **Step 5:** Commit `feat(app): file commands and undo`.

### Task 6: Menu chuột phải trả lại Delete, Paste, Rename

**Files:** Modify `crates/shell/src/{menu,lib}.rs`; Test `crates/shell/tests/menu.rs`

**Interfaces — Produces:** `MenuOutcome` thêm `Delete`, `Paste`, `Rename` (JSON `"delete"`, `"paste"`, `"rename"`).
Quyết định: `QueryContextMenu` thêm `CMF_CANRENAME`; sau khi chọn, đọc verb bằng `GetCommandString(GCS_VERBW)`; khớp `delete`/`paste`/`rename` thì trả về, không `InvokeCommand`. Verb khác hoặc không có verb chạy như cũ. Tách `fn delegated(verb: &str) -> Option<MenuOutcome>`.

- [ ] **Step 1: Viết test:** `delegated_verbs` (ba verb khớp không phân biệt hoa thường; `"copy"`, `"cut"`, `"properties"` → `None`); `menu_offers_rename` (`host().list` của một file có mục nhiều hơn trước một; kiểm bằng cách tìm mục "Rename" hoặc "Đổi tên", bỏ qua khi Windows dùng ngôn ngữ khác).
- [ ] **Step 2:** `cargo test -p sfe-shell --test menu` — FAIL.
- [ ] **Step 3:** Cài đặt.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(shell): hand delete, paste and rename back to the app`.

### Task 7: Phím tắt, thanh lệnh, nút Hoàn tác

**Files:** Create `ui/src/ops/{useFileOps.ts,CommandBar.tsx}`, `ui/src/App.ops.test.tsx`; Modify `ui/src/{App.tsx,ipc.ts,app.css}`, `ui/src/listing/fakeIpc.ts`

**Interfaces — Consumes:** lệnh ở Task 5, `MenuOutcome` ở Task 6. **Produces:**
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
`CommandBar({ ops, onRename })`: nút "Mới" (Thư mục mới, Tệp văn bản mới), "Cắt", "Chép", "Dán", "Đổi tên", "Xóa"; nút không dùng được thì `disabled`.
Quyết định:
- Phím xử lý trong `shortcut` của `App`: chỉ khi không đang gõ (thêm `iframe` và khung Chi tiết vào điều kiện), Cài đặt đóng, `!e.repeat`; khi không xử lý thì không `preventDefault`.
- Sau lệnh ở Danh sách: đọc lại; xóa và cắt giữ vị trí cuộn; tạo, dán, đổi tên chọn `names` và cuộn tới (dùng `restore` sẵn có, không đặt `top`).
- Footer: `status.message` kèm nút "Hoàn tác" khi `undoable`.
- Lệnh lỗi (kể cả tiến trình phụ sập): hiện lỗi, vẫn đọc lại danh sách, không gọi lại lệnh.
- Menu Windows trả `"delete"`/`"paste"`/`"rename"` thì gọi `remove()`, `paste(id nếu là một thư mục)`, hoặc bắt đầu đổi tên.

- [ ] **Step 1: Viết test:** `delete_key_deletes_selection`, `keys_do_nothing_while_typing` (con trỏ ở ô lọc, ô đường dẫn, khung Chi tiết; `Delete`, `Ctrl C/X/V/Z` không gọi ipc), `shift_delete_and_key_repeat_ignored`, `ctrl_c_x_v_call_clipboard_and_paste`, `status_shows_undo_and_click_calls_it`, `buttons_disabled_without_selection`, `menu_delete_outcome_runs_app_delete`, `error_message_shown`.
- [ ] **Step 2:** `npm --prefix ui test -- --run App.ops` — FAIL.
- [ ] **Step 3:** Cài đặt.
- [ ] **Step 4:** `npm --prefix ui test -- --run` và `npm --prefix ui run build` — PASS.
- [ ] **Step 5:** Commit `feat(ui): file commands, shortcuts and undo`.

### Task 8: Đổi tên tại chỗ, tạo mới, menu vùng trống

**Files:** Create `ui/src/ops/BlankMenu.tsx`; Modify `ui/src/{App.tsx,app.css}`, `ui/src/listing/FileTable.tsx`, `ui/src/App.ops.test.tsx`

**Interfaces — Produces:** `FileTableProps` thêm `editing?: number; onEdit(name: string | null): void; onBlankMenu?(at: { x: number; y: number }): void`.
Quyết định: ô nhập bôi sẵn phần trước dấu chấm cuối (thư mục và `.gitignore` bôi cả tên); Enter và blur lưu, Esc bỏ; tên không đổi thì không gọi ipc; đổi phiên thì bỏ chế độ sửa. Sau `fileNew`, mục mới vào chế độ sửa. Menu vùng trống: "Dán", "Thư mục mới", "Tệp văn bản mới", đóng bằng Esc hoặc bấm ra ngoài. Thư mục trống cũng mở được menu này.

- [ ] **Step 1: Viết test:** `f2_edits_and_enter_renames`, `escape_cancels`, `selects_stem_only`, `blur_saves_once` (Enter rồi blur chỉ gọi một lần), `failed_rename_keeps_old_name_and_shows_reason`, `new_folder_starts_editing`, `blank_menu_on_empty_folder`.
- [ ] **Step 2:** `npm --prefix ui test -- --run App.ops` — FAIL.
- [ ] **Step 3:** Cài đặt.
- [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(ui): inline rename and new items`.

### Task 9: Kết quả tìm kiếm và Bản đồ

**Files:** Modify `ui/src/{App.tsx,ops/useFileOps.ts,space/SpaceMap.tsx}`, `ui/src/App.ops.test.tsx`

**Interfaces:** `SpaceMapProps.onSelect(row?: SpaceRow, session?: number)`.
Theo bảng "Theo từng kiểu xem" của spec. Thư mục gốc đang xem và ô gộp không xóa được (`onSelect` đã không gửi ô gộp; kiểm thêm `row.id` khác gốc).

- [ ] **Step 1: Viết test:** `search_allows_delete_across_folders_but_not_paste`, `map_delete_uses_space_command`, `map_has_no_rename_or_paste`, `map_focus_folder_cannot_be_deleted`.
- [ ] **Step 2:** FAIL. - [ ] **Step 3:** Cài đặt. - [ ] **Step 4:** PASS.
- [ ] **Step 5:** Commit `feat(ui): file commands in search and the space map`.

### Task 10: Kiểm cả nhánh

**Files:** Create `docs/gates/file-operations.md`

- [ ] **Step 1:** `cargo test --workspace --locked`, `npm --prefix ui test -- --run`, `npm --prefix ui run build` — đều đạt.
- [ ] **Step 2:** `cargo build --release -p smart-file-explorer -p sfe-shell -p sfe-cli`, rồi `node scripts/gate-scroll.mjs` — dòng đầu dưới 100 ms, p95 tối đa 20 ms. Ghi số vào file gate.
- [ ] **Step 3:** Ghi danh sách người dùng thử tay, chỉ với file mẫu: hộp thoại trùng tên; tiến độ và Dừng rồi Ctrl Z; cắt trong app dán ở File Explorer và ngược lại; xóa trên USB (phải có hỏi trước); Delete và Rename từ menu chuột phải; đóng app lúc đang chép.
- [ ] **Step 4:** Commit `docs: file operation gate results`.
