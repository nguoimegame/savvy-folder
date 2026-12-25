# Smart File Explorer, giai đoạn 1: Nền tảng. Kế hoạch triển khai

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Một app Tauri mở được thư mục 100.000 file mượt mà, có menu chuột phải và kéo thả native, đổi được theme, xem file bằng extension, và cho AI đọc file qua MCP.

**Architecture:** Lõi `sfe-core` (Rust, không biết Tauri) giữ danh sách file, theme, extension và danh mục hành động. App Tauri và lệnh `sfe` (MCP) là hai lớp mỏng cùng gọi lõi đó. React chỉ vẽ các dòng đang nhìn thấy; shell extension của Windows chạy ở tiến trình phụ; extension xem file chạy trong iframe cách ly.

**Tech Stack:** Rust 1.100, Tauri 2.13 (không dùng 3.0 alpha), `windows` 0.62, `drag` 2.2, `rmcp` 3.17, `schemars` 1.2, React 19, TypeScript 7, Vite 8, Vitest 5, `@tanstack/react-virtual` 3, `playwright-core` 1.66.

**Spec:** `docs/superpowers/specs/2026-12-25-smart-file-explorer-design.md`

## Global Constraints

- Chỉ Windows 11 x64. Chữ trên giao diện và thông báo lỗi bằng tiếng Việt; mô tả công cụ cho AI bằng tiếng Anh.
- Hiện dòng đầu dưới 100 ms khi thư mục đã có trong cache; cuộn khoảng 60 fps; RAM khi rảnh dưới 300 MB.
- React không bao giờ giữ toàn bộ danh sách và không gửi đường dẫn tự ghép: nó chỉ gửi `session` và `id` của dòng.
- Giai đoạn này không có thao tác nào của app tự ghi, đổi tên hay xóa file người dùng.
- AI mặc định tắt. Không gửi nội dung file ra mạng.
- Dữ liệu người dùng nằm ở `%APPDATA%\SmartFileExplorer\` (`settings.json`, `themes\`, `extensions\`). Test luôn dùng thư mục tạm, không đụng thư mục này.
- Commit sau mỗi task.

## Review Focus

1. **Tên file lạ** (Unicode hỏng, đường dẫn trên 260 ký tự): vẫn hiện và mở đúng file. Test ở Task 1.
2. **Đổi cách sắp xếp khi trang cũ đang về:** không được hiện dòng cũ sai chỗ, mục đang chọn vẫn là file đó. Test ở Task 2.
3. **Extension treo hoặc lặp vô hạn:** app vẫn bấm được, khung xem báo lỗi sau 5 giây. Test ở Task 7.
4. **AI đi vòng ra ngoài thư mục cho phép** (`..`, junction) **hoặc đọc file chỉ có trên OneDrive:** bị từ chối, không tải file về. Test ở Task 8.
5. **`settings.json` hoặc theme hỏng do sửa tay dở dang:** app vẫn mở, giữ bản hỏng để cứu lại. Test ở Task 5.

## Cấu trúc file

```
Cargo.toml                     workspace
crates/core/src/               error.rs  listing.rs  settings.rs  theme.rs  extension.rs  access.rs  action.rs  actions/
crates/shell/src/              lib.rs (phía gọi)  main.rs → sfe-shell-host.exe (menu chuột phải)
crates/cli/src/main.rs         sfe.exe: mcp, ext check, theme check
src-tauri/src/                 main.rs  commands.rs  ext_protocol.rs
ui/src/                        ipc.ts  App.tsx  listing/  theme/  viewer/  settings/
extensions/text|image/         trình xem có sẵn;  extensions/_sdk/sfe-viewer.js
themes/light.json dark.json
tests/fixtures/ext-hostile|ext-hang/
scripts/gate-scroll.mjs
docs/extending/                viewer.md  theme.md  ai.md  *.schema.json
docs/gates/phase-1.md          kết quả đo
```

Thứ tự: 1 → 2 → 3 và 4 (**điểm dừng**) → 5 → 6 → 7. Task 8 chỉ cần 1 và 5; Task 9 cần 5, 6, 8.

---

### Task 1: Lõi đọc thư mục

**Files:** Create `Cargo.toml`, `.gitignore`, `crates/core/{Cargo.toml,src/lib.rs,src/error.rs,src/listing.rs}`. Test `crates/core/tests/{listing.rs,perf.rs}`

**Interfaces — Produces:**
```rust
pub enum ErrorCode { NotFound, AccessDenied, DriveGone, CloudOnly, OutsideScope, Disabled, TooLarge, Unsupported, Invalid, Io }
pub struct SfeError { pub code: ErrorCode, pub message: String }          // Serialize; message tiếng Việt
pub enum Kind { Folder, File }
pub enum SortKey { Name, Modified, Size }
pub struct View { pub key: SortKey, pub desc: bool, pub filter: String, pub show_hidden: bool }
pub struct Row { pub id: u32, pub name: String, pub ext: String, pub kind: Kind, pub size: Option<u64>, pub modified_ms: i64, pub cloud_only: bool }
pub struct Page { pub version: u64, pub total: u32, pub rows: Vec<Row> }
pub enum ListEvent { Progress { version: u64, total: u32 }, Done { version: u64, total: u32 }, Failed { error: SfeError } }
impl Listing {
    pub fn open(dir: &Path, view: View, on_event: impl Fn(ListEvent) + Send + 'static) -> Arc<Listing>; // đọc ở luồng nền
    pub fn page(&self, start: u32, len: u32) -> Page;       // len tối đa 500
    pub fn set_view(&self, view: View) -> u64;              // trả version mới
    pub fn path_of(&self, id: u32) -> Option<PathBuf>;
    pub fn cancel(&self);
}
```
Mọi kiểu DTO dùng serde `camelCase`; enum sự kiện có tag `type`.

**Quyết định:**
- Đọc bằng `std::fs::read_dir`, giữ tên dạng `OsString`; `Row.name` là bản lossy chỉ để hiện. `ext` là chữ thường, không có dấu chấm.
- `id` là thứ tự đọc và không đổi khi sắp xếp. `version` tăng mỗi khi thứ tự đổi.
- Khóa sắp xếp tên tính một lần mỗi file bằng `LCMapStringEx` với `LCMAP_SORTKEY | SORT_DIGITSASNUMBERS | NORM_IGNORECASE`, locale `vi-VN`. Sau đó chỉ so byte.
- Thư mục luôn đứng trước file. Trong lúc đọc, sắp xếp lại và phát `Progress` khi đủ 256, 2.048, 16.384 mục, rồi lần cuối ở `Done`.
- Bộ lọc bỏ dấu và hoa thường: NFD, bỏ dấu kết hợp, `đ` thành `d`.
- `cloud_only` khi có `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`.

- [ ] **Step 1: Tạo workspace** với `git init`, crate `sfe-core`, và khai báo kiểu ở trên để biên dịch được (thân hàm `todo!()`).
- [ ] **Step 2: Viết test** trong `listing.rs`, dùng `tempfile`. Hàm phụ `open_wait(dir, view) -> Arc<Listing>` chờ `Done`, `names(&Listing) -> Vec<String>`.
```rust
#[test] fn sorts_naturally_folders_first() {
    // file10.txt, file2.txt, Đà Lạt.txt, dz.txt, thư mục "z"
    assert_eq!(names(&l), ["z", "dz.txt", "Đà Lạt.txt", "file2.txt", "file10.txt"]);
}
#[test] fn filter_ignores_vietnamese_marks() { /* "Hợp đồng.pdf", "ảnh.png"; filter "hop dong" */ assert_eq!(names(&l), ["Hợp đồng.pdf"]); }
#[test] fn ids_survive_reorder() { /* tìm id của a.txt, set_view(desc), version tăng */ assert_eq!(l.path_of(id).unwrap().file_name().unwrap(), "a.txt"); }
#[test] fn invalid_unicode_name_resolves_to_real_file() { /* OsString::from_wide(&[0x61, 0xD800]) */ assert!(l.path_of(id).unwrap().exists()); }
#[test] fn long_path_is_listed() { /* đường dẫn trên 300 ký tự */ assert_eq!(l.page(0, 10).total, 1); }
#[test] fn missing_folder_reports_not_found() { assert!(matches!(event, ListEvent::Failed { error } if error.code == ErrorCode::NotFound)); }
#[test] fn hidden_files_are_skipped_by_default() { assert_eq!(names(&l), ["visible.txt"]); }
#[test] fn page_past_end_is_empty() { assert!(l.page(999, 50).rows.is_empty()); }
```
- [ ] **Step 3: Chạy** `cargo test -p sfe-core`. Expected: FAIL vì `todo!()`.
- [ ] **Step 4: Viết phần thân** trong `listing.rs` và `error.rs`.
- [ ] **Step 5: Chạy lại** `cargo test -p sfe-core`. Expected: tất cả PASS.
- [ ] **Step 6: Viết test tốc độ** `perf.rs`, đánh dấu `#[ignore]`. Tạo 100.000 file rỗng một lần tại `target/fixtures/100k` bằng 8 luồng, lần sau dùng lại. Đọc một lượt cho ấm cache rồi đo:
```rust
assert!(first_progress < Duration::from_millis(50));
assert!(done < Duration::from_millis(1500));
assert!(set_view_time < Duration::from_millis(100));
```
- [ ] **Step 7: Chạy** `cargo test -p sfe-core --release --test perf -- --ignored`. Expected: PASS.
- [ ] **Step 8: Commit** `feat(core): read, sort and filter folders in Rust`

---

### Task 2: Cửa sổ app và danh sách 100.000 dòng (cổng 1)

**Files:** Create `src-tauri/{Cargo.toml,tauri.conf.json,build.rs,capabilities/main.json,src/main.rs,src/commands.rs}`, `ui/{package.json,vite.config.ts,index.html,src/main.tsx,src/App.tsx,src/ipc.ts,src/listing/useListing.ts,src/listing/FileTable.tsx}`, `scripts/gate-scroll.mjs`. Test `ui/src/listing/*.test.tsx`

**Interfaces:**
- Consumes: `Listing`, `View`, `Page`, `ListEvent` (Task 1).
- Produces, lệnh Tauri và bản TypeScript trong `ipc.ts`:
```ts
openDir(path: string, view: View, onEvent: (e: ListEvent) => void): Promise<number>  // session
rows(session: number, start: number, len: number): Promise<Page>
setView(session: number, view: View): Promise<number>
closeDir(session: number): Promise<void>
useListing(ipc: Ipc, path: string, view: View): { total: number; version: number; row(i: number): Row | undefined; ensure(start: number, end: number): void; error?: SfeError; done: boolean; session?: number }
<FileTable listing selected={Set<number>} onSelect onOpen onContextMenu onDragOut />   // chọn theo Row.id
```

**Quyết định:**
- `useListing` lấy từng khối 200 dòng, nhớ theo `version`. Trang có `version` khác bản hiện tại thì bỏ và xin lại.
- `FileTable` dùng `@tanstack/react-virtual`, dòng cao 37 px, `overscan` 12. Dòng chưa có dữ liệu hiện khung xám.
- `App.tsx` ở giai đoạn này chỉ có ô đường dẫn, bảng và khung phải. Tab, thanh bên, thanh lệnh thuộc kế hoạch 2.
- App nhận `--open <dir>`. Capability `main` chỉ gắn với cửa sổ `main`, không khai báo `remote`.
- CSP của app: `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src ipc: http://ipc.localhost; frame-src http://sfe-ext.localhost`.

- [ ] **Step 1: Dựng khung** Tauri + Vite + React ở `src-tauri` và `ui`, thêm vào workspace. Run: `npm --prefix ui ci; cargo build -p smart-file-explorer`. Expected: biên dịch xong.
- [ ] **Step 2: Viết test** với `Ipc` giả:
```tsx
it("bỏ trang của version cũ")        // rows() cũ trả về sau setView → row(0) là dòng mới, không phải dòng cũ
it("giữ mục đang chọn khi đổi thứ tự") // chọn id 7, đổi thứ tự → dòng có aria-selected="true" vẫn là file id 7
it("chỉ vẽ dòng nhìn thấy")          // total 100000, khung cao 740 → số dòng trong DOM ≤ 50
it("hiện lỗi không có quyền")        // Failed accessDenied → "Bạn không có quyền mở thư mục này." và nút "Thử lại"
it("báo thư mục trống")              // Done total 0 → "Thư mục này đang trống"
```
- [ ] **Step 3: Chạy** `npm --prefix ui test -- --run`. Expected: FAIL.
- [ ] **Step 4: Viết** `useListing.ts`, `FileTable.tsx`, `App.tsx`, `commands.rs` (giữ `Mutex<HashMap<u32, Arc<Listing>>>`; mở thư mục mới thì `cancel` session cũ).
- [ ] **Step 5: Chạy lại** test UI. Expected: PASS.
- [ ] **Step 6: Viết `gate-scroll.mjs`.** Mở bản release với `--open target/fixtures/100k` và biến môi trường `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, nối bằng `playwright-core` `connectOverCDP`. Đo ba số, in JSON, thoát mã 1 nếu trượt:
  - `firstRowMs` từ `openDir` đến khi vẽ dòng đầu: dưới 100
  - `frameP95Ms` khi cuộn 5 giây: tối đa 20
  - `idleMb`, tổng private working set của app và các tiến trình WebView2 con sau 10 giây nghỉ: dưới 300
- [ ] **Step 7: Chạy** `npm --prefix ui run build; cargo build --release -p smart-file-explorer; node scripts/gate-scroll.mjs`. Expected: cả ba đạt. Ghi số vào `docs/gates/phase-1.md`.
- [ ] **Step 8: Commit** `feat(app): virtualized file table backed by Rust`

---

### Task 3: Menu chuột phải của Windows (cổng 2)

**Files:** Create `crates/shell/{Cargo.toml,src/lib.rs,src/main.rs,src/menu.rs}`. Modify `src-tauri/src/commands.rs`, `ui/src/ipc.ts`, `ui/src/App.tsx`. Test `crates/shell/tests/menu.rs`

**Interfaces:**
- Consumes: `Listing::path_of`.
- Produces:
```rust
pub struct MenuItem { pub title: String, pub children: Vec<MenuItem> }
pub enum MenuOutcome { Invoked, Cancelled }
impl ShellHost {
    pub fn new(exe: PathBuf) -> Self;                                    // tự khởi động khi cần
    pub fn list(&self, paths: &[PathBuf]) -> Result<Vec<MenuItem>, SfeError>;
    pub fn show(&self, paths: &[PathBuf], at: Option<(i32, i32)>) -> Result<MenuOutcome, SfeError>; // None = tại con trỏ
}
```
TypeScript: `showContextMenu(session: number, ids: number[]): Promise<"invoked" | "cancelled">`

**Quyết định:**
- `sfe-shell-host.exe` nhận và trả từng dòng JSON qua stdin/stdout. Đường dẫn gửi dạng mảng mã UTF-16 để không hỏng tên lạ.
- Tiến trình phụ chạy luồng STA, dùng `IShellFolder::GetUIObjectOf` lấy `IContextMenu`, chuyển tiếp thông điệp cho `IContextMenu2/3` để menu con được nạp. App gọi `AllowSetForegroundWindow` trước khi hiện menu.
- Giữ một tiến trình chờ sẵn; chết thì lần gọi sau khởi động lại.
- Sau `invoked`, UI mở lại thư mục để thấy thay đổi (theo dõi tự động thuộc kế hoạch 2).

- [ ] **Step 1: Viết test**
```rust
#[test] fn lists_standard_commands() { assert!(!host.list(&[file]).unwrap().is_empty()); }
#[test] fn lists_third_party_commands() { // chỉ chạy khi có SFE_EXPECT_MENU; tìm cả trong menu con
    assert!(contains(&items, &std::env::var("SFE_EXPECT_MENU").unwrap())); }
#[test] fn recovers_after_host_dies() { host.kill_for_test(); assert!(host.list(&[file]).is_ok()); }
#[test] fn missing_file_is_not_found() { assert_eq!(err.code, ErrorCode::NotFound); }
```
- [ ] **Step 2: Chạy** `cargo test -p sfe-shell`. Expected: FAIL.
- [ ] **Step 3: Viết** `menu.rs`, `main.rs`, `lib.rs`; nối lệnh `show_context_menu`.
- [ ] **Step 4: Chạy** `$env:SFE_EXPECT_MENU='TortoiseGit'; cargo test -p sfe-shell`. Expected: PASS.
- [ ] **Step 5: Thử tay** trong app: bấm phải một file trong thư mục tạm, thấy menu Windows có TortoiseGit, chọn Properties thì hộp thoại mở. Ghi vào `docs/gates/phase-1.md`.
- [ ] **Step 6: Commit** `feat(shell): native context menu in a helper process`

---

### Task 4: Kéo file sang app khác (cổng 3)

**Files:** Create `src-tauri/src/drag_out.rs`, `src-tauri/icons/drag.png`. Modify `src-tauri/src/commands.rs`, `ui/src/ipc.ts`, `ui/src/listing/FileTable.tsx`. Test `ui/src/listing/FileTable.test.tsx`

**Interfaces — Produces:** `startDrag(session: number, ids: number[]): Promise<"dropped" | "cancelled">`

**Quyết định:** dùng crate `drag` 2.2 (không dùng plugin JS, để UI không tự gửi đường dẫn), chế độ **chỉ sao chép** ở giai đoạn này. Bắt đầu kéo khi giữ chuột trái và di quá 5 px. Kéo một dòng chưa chọn thì chỉ kéo dòng đó; kéo dòng đã chọn thì kéo cả nhóm.

- [ ] **Step 1: Viết test UI**
```tsx
it("kéo cả nhóm đang chọn")     // chọn 1,2,3; kéo dòng 2 → onDragOut([1,2,3])
it("kéo dòng chưa chọn thì chỉ dòng đó") // chọn 1; kéo dòng 5 → onDragOut([5])
it("di dưới 5 px vẫn là bấm")   // onDragOut không được gọi, onSelect được gọi
```
- [ ] **Step 2: Chạy** test UI. Expected: FAIL. **Step 3: Viết** `drag_out.rs` và xử lý con trỏ. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Thử tay** với file trong thư mục tạm: thả vào File Explorer, vào Notepad, và nhấn Esc giữa chừng. Cả ba đúng, file gốc còn nguyên. Ghi vào `docs/gates/phase-1.md`.
- [ ] **Step 6: Commit** `feat(app): drag files to other apps`

> **ĐIỂM DỪNG.** Báo ba kết quả cổng cho người dùng. Cổng nào trượt mà sửa không được thì dừng, bàn lại lựa chọn Tauri trước khi làm tiếp. Phần lõi Rust giữ được dù đổi giao diện.

---

### Task 5: Cài đặt và theme

**Files:** Create `crates/core/src/{settings.rs,theme.rs}`, `themes/{light,dark}.json`, `ui/src/theme/{applyTheme.ts,ThemePicker.tsx}`. Modify `commands.rs`, `ipc.ts`, `App.tsx`. Test `crates/core/tests/{settings.rs,theme.rs}`, `ui/src/theme/applyTheme.test.ts`

**Interfaces — Produces:**
```rust
pub struct Settings { pub theme: String /* "system" */, pub ai: AiSettings }
pub struct AiSettings { pub enabled: bool /* false */, pub roots: Vec<PathBuf> /* [] */ }
pub fn load_settings(dir: &Path) -> Settings;                 // file hỏng → đổi tên thành settings.broken.json, trả mặc định
pub fn save_settings(dir: &Path, s: &Settings) -> Result<(), SfeError>; // ghi file tạm rồi đổi tên
pub struct Issue { pub path: String, pub message: String }
pub struct Theme { pub id: String, pub name: String, pub appearance: Appearance /* Light|Dark */, pub tokens: BTreeMap<String, String> }
pub fn parse_theme(json: &str) -> Result<Theme, Vec<Issue>>;
pub struct ThemeSet { pub themes: Vec<Theme>, pub problems: Vec<(PathBuf, Vec<Issue>)> }
pub fn load_themes(builtin: &Path, user: &Path) -> ThemeSet;
```
TypeScript: `applyTheme(root: HTMLElement, theme: Theme): void` đặt biến CSS `--<token>` và `color-scheme`.

**Quyết định:**
- Đủ 18 token, giá trị `#rrggbb` hoặc `#rrggbbaa`. Token lạ, thiếu hay sai dạng đều là lỗi, nên theme không chèn được CSS.
- Tương phản tối thiểu 4,5 cho các cặp `ink/surface`, `ink/panel`, `ink/sel`, `mute/surface`, `mute/panel`, `onacc/acc`.
- Nạp lại theme khi cửa sổ được chọn trở lại, nên sửa file JSON rồi quay về app là thấy. Theme đang dùng bị lỗi thì giữ màu hiện tại và báo lỗi trong bảng chọn.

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

- [ ] **Step 1: Viết test**
```rust
#[test] fn builtin_themes_are_valid() { /* cả hai file parse Ok, đủ 18 token */ }
#[test] fn rejects_css_in_value() { /* "acc": "red;}body{" */ assert_eq!(issues[0].path, "tokens.acc"); }
#[test] fn reports_every_problem_at_once() { /* thiếu ink, thừa foo */ assert_eq!(issues.len(), 2); }
#[test] fn rejects_low_contrast() { /* ink = surface */ assert!(issues[0].message.contains("4,5")); }
#[test] fn broken_user_theme_does_not_hide_others() { assert_eq!((set.themes.len(), set.problems.len()), (2, 1)); }
#[test] fn broken_settings_are_kept_and_defaults_used() { assert!(dir.join("settings.broken.json").exists()); assert!(!s.ai.enabled); }
#[test] fn settings_round_trip() { assert_eq!(load_settings(dir), saved); }
```
- [ ] **Step 2: Chạy** `cargo test -p sfe-core --test theme --test settings`. Expected: FAIL. **Step 3: Viết** hai module và hai file theme. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Viết test** `applyTheme` (đặt đủ 18 biến, đổi `color-scheme`), rồi `ThemePicker` với các mục "Theo Windows", từng theme, và danh sách theme lỗi kèm lý do. Run: test UI. Expected: PASS.
- [ ] **Step 6: Thay mọi màu trong UI** bằng biến. Run: `rg -n "#[0-9a-fA-F]{3,8}\b" ui/src -g "!*.test.*"`. Expected: không có kết quả.
- [ ] **Step 7: Commit** `feat: settings and JSON themes`

---

### Task 6: Nạp extension và phục vụ file của nó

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

Manifest mẫu: `{ "api": 1, "id": "text", "name": "Văn bản", "version": "1.0.0", "entry": "index.html", "extensions": ["txt", "md"], "maxBytes": 1048576 }`

**Quyết định:**
- `id` khớp `^[a-z0-9-]{2,40}$` và trùng tên thư mục; `api` phải bằng 1; `maxBytes` từ 1 đến 536870912; `extensions` là chữ thường, không dấu chấm, không rỗng.
- Extension của người dùng thắng bản có sẵn cho cùng định dạng; cùng cấp thì theo thứ tự `id`. Không được trùng `id` với bản có sẵn.
- Địa chỉ `http://sfe-ext.localhost/<id>/<file>`; `/_sdk/sfe-viewer.js` là thư viện dùng chung.
- `asset` chuẩn hóa đường dẫn và từ chối nếu ra ngoài thư mục extension, kể cả qua junction.
- Mọi phản hồi có `X-Content-Type-Options: nosniff`, `Access-Control-Allow-Origin: *` và CSP: `default-src 'none'; script-src http://sfe-ext.localhost 'wasm-unsafe-eval'; style-src http://sfe-ext.localhost 'unsafe-inline'; img-src http://sfe-ext.localhost blob: data:; media-src blob:; font-src http://sfe-ext.localhost; connect-src 'none'; form-action 'none'; base-uri 'none'`.

- [ ] **Step 1: Viết test**
```rust
#[test] fn user_viewer_wins_over_builtin() { assert_eq!(store.viewer_for("txt").unwrap().id, "my-text"); }
#[test] fn format_lookup_ignores_case() { assert!(store.viewer_for("TXT").is_some()); }
#[test] fn asset_cannot_escape() { for p in ["../secret.txt", "..%2fsecret.txt", "C:/Windows/win.ini", "link/secret.txt"] { assert!(store.asset("text", p).is_err()); } }
#[test] fn check_lists_all_manifest_issues() { /* id hoa, api 2, thiếu entry */ assert_eq!(issues.len(), 3); }
#[test] fn bad_extension_does_not_block_good_ones() { assert!(store.viewer_for("txt").is_some()); assert_eq!(store.problems().len(), 1); }
```
- [ ] **Step 2: Chạy** `cargo test -p sfe-core --test extension`. Expected: FAIL. **Step 3: Viết** `extension.rs` và `ext_protocol.rs`. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Commit** `feat: load viewer extensions`

---

### Task 7: Khung xem file và hai trình xem có sẵn

**Files:** Create `ui/src/viewer/{protocol.ts,ViewerHost.tsx}`, `extensions/_sdk/sfe-viewer.js`, `extensions/text/*`, `extensions/image/*`, `tests/fixtures/{ext-hostile,ext-hang}/*`, `scripts/check-sandbox.mjs`. Modify `commands.rs`, `ipc.ts`, `App.tsx`. Test `ui/src/viewer/ViewerHost.test.tsx`

**Interfaces:**
- Consumes: `viewerFor`, `Theme`, `Listing::path_of`.
- Produces: `readRange(session: number, id: number, offset: number, len: number): Promise<ArrayBuffer>` (tối đa 4 MiB mỗi lần) và `<ViewerHost session row theme />`.
- Tin nhắn, mọi tin có `sfe: 1` và `openId`:
```ts
type ToViewer = { type: "open"; file: { name: string; ext: string; size: number }; theme: Theme } | { type: "theme"; theme: Theme } | { type: "data"; req: number; bytes: ArrayBuffer } | { type: "denied"; req: number; message: string };
type FromViewer = { type: "ready" } | { type: "shown" } | { type: "read"; req: number; offset: number; len: number } | { type: "fail"; message: string };
```
- Thư viện cho người viết extension:
```js
sfeViewer({ async open(file, ctx) {}, theme(theme) {} })   // theme() không bắt buộc
ctx.read(offset, len); ctx.readAll(); ctx.text();          // text(): UTF-8, UTF-16 có BOM, cuối cùng là windows-1258
```
SDK tự đặt biến `--sfe-<token>` và gửi `shown` khi `open` xong, `fail` khi `open` ném lỗi.

**Quyết định:**
- `<iframe sandbox="allow-scripts">`. Chỉ nhận tin có `event.source` đúng iframe và `openId` hiện tại.
- Extension không chỉ định được file: `read` luôn là file đang mở. File lớn hơn `maxBytes`: `ctx.read` vẫn dùng được trong phạm vi đó, `readAll` và `text` trả phần đầu; khung hiện "Đang hiện 1 MB đầu" theo số thật.
- Quá 5 giây chưa có `shown` thì gỡ iframe, hiện "Trình xem không phản hồi." và nút "Thử lại". Không có trình xem thì hiện "Chưa có trình xem cho file .xyz". File chỉ có trên đám mây thì hiện nút "Tải về để xem", không tự tải.
- `text`: txt, md, log, json, csv, xml, yaml, toml, ini, js, ts, tsx, css, html, py, rs, cs, java, sql, ps1, sh. Hiện bằng `textContent`. `image`: png, jpg, jpeg, gif, webp, bmp, svg, hiện bằng `<img>` từ blob, `maxBytes` 100 MB.

- [ ] **Step 1: Viết test UI**
```tsx
it("bỏ tin từ cửa sổ khác")          // event.source lạ → readRange không được gọi
it("bỏ tin của file trước")          // openId cũ → không trả dữ liệu
it("từ chối đọc quá maxBytes")       // → denied
it("báo treo sau 5 giây")            // fake timers → "Trình xem không phản hồi.", iframe đã gỡ
it("không tự tải file đám mây")      // cloudOnly → nút "Tải về để xem", readRange không được gọi
```
- [ ] **Step 2: Chạy.** Expected: FAIL. **Step 3: Viết** `protocol.ts`, `ViewerHost.tsx`, SDK, hai trình xem, lệnh `read_range`. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Kiểm tra cách ly trong app thật.** `ext-hostile` thử và ghi kết quả từng cách ra màn hình; `check-sandbox.mjs` mở app bằng CDP với `--ext-dir tests/fixtures`, một máy chủ HTTP cục bộ đếm yêu cầu, và xác nhận **tất cả** thất bại:
  - gọi `window.__TAURI_INTERNALS__.invoke("open_dir")` và gửi thẳng tới `http://ipc.localhost`
  - `fetch`, `WebSocket`, `<img src>`, và tự chuyển trang tới máy chủ cục bộ
  - đọc `parent.document`, `localStorage`

  Với `ext-hang` (vòng lặp vô hạn): trong lúc treo, bấm một dòng khác phải có phản hồi dưới 500 ms. Run: `node scripts/check-sandbox.mjs`. Expected: `0 lọt, app vẫn phản hồi`.

  Nếu lệnh Tauri gọi được từ iframe: chặn trong Rust bằng một mã ngẫu nhiên mỗi lần mở app, chỉ trao cho khung chính và kiểm tra ở mọi lệnh; chạy lại đến khi đạt. Không đi tiếp khi còn lọt.
- [ ] **Step 6: Commit** `feat: sandboxed file viewers with text and image`

---

### Task 8: Danh mục hành động và quyền cho AI

**Files:** Create `crates/core/src/{access.rs,action.rs}`, `crates/core/src/actions/{mod.rs,list_roots.rs,list_folder.rs,file_info.rs,read_text.rs,find_by_name.rs}`. Test `crates/core/tests/{access.rs,actions.rs}`

**Interfaces:**
- Consumes: `Listing`, `AiSettings`, `SfeError`.
- Produces:
```rust
pub enum Caller { User, Ai(AiSettings) }
impl Caller { pub fn check(&self, path: &Path) -> Result<PathBuf, SfeError>; }   // trả đường dẫn thật đã chuẩn hóa
pub enum Risk { Read, Change }
pub struct ActionSpec { pub id: &'static str, pub title: &'static str, pub description: &'static str, pub risk: Risk, pub input_schema: serde_json::Value }
pub trait Action: Send + Sync { fn spec(&self) -> ActionSpec; fn run(&self, caller: &Caller, input: Value) -> Result<Value, SfeError>; }
impl Registry { pub fn standard() -> Self; pub fn specs(&self) -> Vec<ActionSpec>; pub fn run(&self, id: &str, caller: &Caller, input: Value) -> Result<Value, SfeError>; }
```

| Hành động | Đầu vào | Trả về |
|---|---|---|
| `list_roots` | không có | `roots` |
| `list_folder` | `path`, `offset`=0, `limit`=200 (tối đa 500) | `total`, `items[{path,name,kind,size,modified}]` |
| `file_info` | `path` | một `item` |
| `read_text` | `path`, `offset`=0, `max_bytes`=65536 (tối đa 262144) | `text`, `size`, `truncated` |
| `find_by_name` | `root`, `query`, `limit`=50 (tối đa 200) | `items`, `stopped_early` |

**Quyết định:**
- Quyền kiểm tra trong `Registry::run` và từng hành động bằng `Caller::check`: `canonicalize` cả gốc lẫn đích rồi so theo từng thành phần. `Registry::run` từ chối `Risk::Change` từ AI.
- `find_by_name` bỏ dấu như bộ lọc ở Task 1, không đi theo symlink hay junction, dừng sau 10 giây.
- `read_text` từ chối file nhị phân (có byte 0 trong 8 KB đầu và không có BOM UTF-16) bằng `Unsupported`, file đám mây bằng `CloudOnly`.
- `modified` là ISO 8601. Schema sinh bằng `schemars`, tham số lạ là lỗi.

- [ ] **Step 1: Viết test**
```rust
#[test] fn ai_is_off_by_default() { assert_eq!(err.code, ErrorCode::Disabled); }
#[test] fn ai_cannot_leave_roots() { for p in [dotdot, junction_out, sibling_with_same_prefix] { assert_eq!(check(p).code, ErrorCode::OutsideScope); } } // C:\a\docs so với C:\a\docs2
#[test] fn change_actions_are_refused_for_ai() { assert_eq!(err.code, ErrorCode::Disabled); }
#[test] fn cloud_only_file_is_not_read() { assert_eq!(err.code, ErrorCode::CloudOnly); } // thuộc tính truyền qua hàm phụ thuần is_cloud_only(u32)
#[test] fn read_text_truncates() { assert_eq!((out["truncated"].as_bool(), out["size"].as_u64()), (Some(true), Some(100_000))); }
#[test] fn read_text_rejects_binary() { assert_eq!(err.code, ErrorCode::Unsupported); }
#[test] fn find_does_not_follow_junction_loop() { assert_eq!(items.len(), 1); }
#[test] fn every_action_has_schema_and_description() { for s in Registry::standard().specs() { assert!(s.description.len() > 20 && s.input_schema["type"] == "object"); } }
```
- [ ] **Step 2: Chạy** `cargo test -p sfe-core --test access --test actions`. Expected: FAIL. **Step 3: Viết** các module. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): action registry with scoped AI access`

---

### Task 9: Lệnh `sfe` cho AI, màn cài đặt và tài liệu mở rộng

**Files:** Create `crates/cli/{Cargo.toml,src/main.rs,src/mcp.rs,src/check.rs}`, `ui/src/settings/SettingsPanel.tsx`, `docs/extending/{viewer.md,theme.md,ai.md,theme.schema.json,manifest.schema.json}`. Modify `App.tsx`, `commands.rs`. Test `crates/cli/tests/{mcp.rs,check.rs}`, `ui/src/settings/SettingsPanel.test.tsx`

**Interfaces — Consumes:** `Registry`, `Caller`, `load_settings`, `check_extension`, `parse_theme`.

**Produces:**
- `sfe mcp`: MCP qua stdio. Danh sách công cụ lấy từ `Registry::specs()` có `Risk::Read`. Đọc lại `settings.json` ở **mỗi** lần gọi, nên tắt quyền có hiệu lực ngay.
- `sfe ext check <thư mục> [--json]`, `sfe theme check <file> [--json]`. Mã thoát 0 khi hợp lệ, 1 khi có lỗi. JSON: `{ "ok": bool, "issues": [{ "path", "message" }] }`.
- Biến `SFE_DATA_DIR` thay thư mục dữ liệu, dùng cho test.

**Quyết định:** hiện thực `ServerHandler` của `rmcp` bằng tay (`list_tools`, `call_tool`) thay vì macro, vì công cụ đến từ danh mục. Kiểm tra đúng chữ ký tại docs.rs/rmcp/3.17.0. Lỗi hành động trả về dạng kết quả lỗi có `code` và `message`, không làm đứt kết nối. Log chỉ ra stderr.

- [ ] **Step 1: Viết test** `mcp.rs` dùng client `rmcp` khởi động `sfe mcp` thật:
```rust
#[tokio::test] async fn tools_match_registry() { assert_eq!(tool_names, ["file_info", "find_by_name", "list_folder", "list_roots", "read_text"]); }
#[tokio::test] async fn disabled_by_default_explains_how_to_enable() { assert!(text.contains("Cài đặt")); assert!(is_error); }
#[tokio::test] async fn turning_off_takes_effect_without_restart() { /* đọc được, sửa settings.json, gọi lại */ assert!(is_error); }
#[tokio::test] async fn bad_arguments_keep_connection_alive() { /* gọi sai rồi gọi list_roots */ assert!(ok); }
```
và `check.rs`: hai extension và hai theme có sẵn trả mã 0; manifest lỗi trả mã 1 kèm đủ `issues`; hai file schema trong `docs/extending` khớp bản sinh từ `schemars`.
- [ ] **Step 2: Chạy** `cargo test -p sfe-cli`. Expected: FAIL. **Step 3: Viết** `mcp.rs`, `check.rs`, `main.rs`. **Step 4: Chạy lại.** Expected: PASS.
- [ ] **Step 5: Viết `SettingsPanel`** và test: có `ThemePicker`; công tắc AI mặc định tắt; bật mà chưa có thư mục thì nhắc "Chọn ít nhất một thư mục."; thêm, bỏ thư mục; nút "Chép cấu hình MCP" chép `{ "mcpServers": { "smart-file-explorer": { "command": "<đường dẫn sfe.exe>", "args": ["mcp"] } } }`. Câu bắt buộc cạnh công tắc: "Cho AI đọc các thư mục dưới đây. Nếu AI bạn dùng chạy trên đám mây, nội dung file nó đọc sẽ rời khỏi máy này."
- [ ] **Step 6: Viết tài liệu**, mỗi file tự đủ để đưa cho một AI:
  - `viewer.md`: cấu trúc thư mục, manifest, API của SDK, giới hạn cách ly, một ví dụ hoàn chỉnh xem CSV thành bảng, và lệnh kiểm tra
  - `theme.md`: ý nghĩa 18 token, quy tắc tương phản, lệnh kiểm tra
  - `ai.md`: cách bật, cách nối MCP, từng công cụ, từng mã lỗi và cách xử lý
- [ ] **Step 7: Thử ví dụ trong `viewer.md` đúng như viết:** chép ra thư mục tạm, chạy `sfe ext check`, mở một file CSV trong app. Expected: hiện thành bảng.
- [ ] **Step 8: Chạy toàn bộ**, song song: `cargo test --workspace`, `npm --prefix ui test -- --run`; sau đó `node scripts/gate-scroll.mjs`, `node scripts/check-sandbox.mjs`. Expected: tất cả đạt, RAM vẫn dưới 300 MB. Cập nhật `docs/gates/phase-1.md`.
- [ ] **Step 9: Commit** `feat: sfe CLI with MCP server, settings and extension docs`

---

## Các kế hoạch sau

Mỗi mục một kế hoạch riêng, viết sau khi mục trước xong.

- **2. Duyệt file:** giao diện màn 1 và 4, thao tác file bằng `IFileOperation`, nhật ký hoàn tác, theo dõi thư mục, thumbnail, dung lượng thư mục, Ctrl K dùng `Registry`. Thêm hành động `propose_changes` để AI đề xuất, người dùng duyệt.
- **3. Tìm kiếm:** chỉ mục tên và nội dung, OCR, tìm theo nghĩa. Thêm hành động `search`.
- **4. Dọn dẹp và tóm tắt:** màn 3, file trùng, đặt lại tên, tóm tắt. Trình xem PDF và Office viết theo chuẩn extension.
