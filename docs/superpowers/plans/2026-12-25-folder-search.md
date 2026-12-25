# Tìm file trong thư mục đang mở: kế hoạch triển khai

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Bước dùng checkbox `- [ ]`.

**Goal:** Ctrl K tìm theo tên trong thư mục đang mở và mọi cấp bên dưới, nhanh kiểu Everything, không cần quyền quản trị.
**Architecture:** `crates/core/src/search/` phân tích câu tìm và quét tên trên cây `Space` có sẵn của Bản đồ. `src-tauri` cho phiên tìm kiếm dùng chung các lệnh `rows`, `open_item`, `show_context_menu`… với phiên thư mục, nên bảng file và khung chi tiết dùng lại nguyên vẹn. `ui/src/search/` thêm ô tìm và dòng trạng thái.
**Tech Stack:** Rust 2024, Tauri 2, React 19, TypeScript, Vitest.
**Spec:** `docs/superpowers/specs/2026-12-25-folder-search-design.md`

## Điều kiện bắt đầu
Nhánh `feat/space-map` đã làm xong kế hoạch `2026-12-25-space-map.md` và đã gộp. Làm trên nhánh mới `feat/folder-search` tách từ đó. Kế hoạch này viết khi Task 4 đến 8 của Bản đồ chưa xong; nếu code thật khác `space/watch.rs`, `src-tauri/src/space.rs` hay `mode` trong `App.tsx` như kế hoạch đó mô tả, sửa phần Interfaces ở đây trước khi code. Task 1 và 2 không phụ thuộc Bản đồ.

## Global Constraints
- Ở Danh sách: không đọc cây, không theo dõi, không gọi `search_open`.
- Tối đa một cây trong RAM, chung cho Bản đồ và tìm kiếm. Số của Bản đồ không đổi.
- Chữ giao diện và lỗi bằng tiếng Việt. Không thêm gói phụ thuộc mới; Win32 gọi qua `extern "system"`.
- React không giữ cả danh sách và chỉ gửi `id`; việc ghép đường dẫn từ `id` nằm ở Rust.
- App không tự ghi, xóa file người dùng; không tải file chỉ có trên đám mây.
- Đọc bằng tối đa 8 luồng. 1 kb = 1024 byte. Dữ liệu đọc xong giữ 5 phút sau khi rời tìm kiếm; đọc dở thì bỏ.
- Mục tiêu (release, máy này): kết quả đầu dưới 300 ms; đổi câu tìm 2 triệu mục dưới 50 ms, có `\` dưới 150 ms; RAM thêm dưới 320 MB; RAM rảnh dưới 300 MB; Danh sách giữ dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms.
- Commit sau mỗi task trên `feat/folder-search`, chỉ thêm đúng file của task. Không push.

## Review Focus
1. Mở tìm kiếm bên trong một junction nằm dưới vùng đã đọc: phải đọc thư mục đó, không được báo "không có kết quả". (Task 3)
2. File đang chọn bị xóa hoặc đổi tên ở app khác, rồi người dùng bấm Enter hay mở menu: báo "Không tìm thấy mục này.", không đụng file khác. (Task 3, 5)
3. Tìm trong thư mục vốn đã ẩn như `AppData`: các mục bên trong không bị coi là ẩn vì `AppData`. (Task 4)
4. Bấm nhanh Ctrl K, Esc, Bản đồ, Ctrl K: lệnh đóng đến muộn không được dừng cây mà màn mới đang dùng. (Task 6)
5. Gõ tiếng Việt bằng bộ gõ, sửa chữ liên tục: kết quả cuối luôn ứng với chữ đang hiện; Enter hay Esc khi đang ghép chữ không mở file, không đóng tìm kiếm. (Task 7, 8)

---

### Task 1: Chặn menu khi các mục khác thư mục
**Files:** Modify `crates/core/src/path.rs`, `crates/shell/src/menu.rs`, `src-tauri/src/commands.rs`; Test `crates/core/tests/odd_names.rs`, `crates/shell/tests/menu.rs`

**Interfaces — Produces:**
```rust
// path.rs
pub const MIXED_FOLDERS: &str = "Các mục đang chọn nằm ở nhiều thư mục. Chọn các mục trong cùng một thư mục để dùng menu.";
pub fn same_folder(paths: &[PathBuf]) -> bool; // so thư mục cha, không phân biệt hoa thường; 0 hoặc 1 mục là true
```
- [ ] **Step 1: Viết test**
  - `same_folder_ignores_case`: `C:\a\1`, `c:\A\2` → true; `C:\a\1`, `C:\b\1` → false; `C:\1`, `C:\a\1` → false; `\\?\C:\a.\1`, `C:\a.\2` → true (so sau `plain`).
  - `rejects_items_from_different_folders` (shell): tạo `a\x.txt`, `b\x.txt`; `host().list(&[a, b])` → lỗi `ErrorCode::Unsupported`, `message == MIXED_FOLDERS`; hai file cùng thư mục vẫn có menu.
- [ ] **Step 2:** `cargo test -p sfe-core --test odd_names` và `cargo test -p sfe-shell --test menu` → FAIL.
- [ ] **Step 3:** Viết `same_folder`. Gọi nó ở đầu `context_menu` trong `menu.rs` (trước `SHParseDisplayName`) và trong lệnh `show_context_menu`. Không gọi cho `start_drag`: thư viện `drag` 2.2 tạo ID từ đường dẫn đầy đủ của từng file nên không nhầm; Task 9 thử lại bằng tay.
- [ ] **Step 4:** Chạy lại → PASS. Commit `fix(shell): refuse one menu for items in different folders`.

### Task 2: Câu tìm
**Files:** Create `crates/core/src/search/mod.rs`, `crates/core/src/search/query.rs`; Modify `crates/core/src/lib.rs` (`pub mod search;`), `crates/core/src/win.rs`; Test `crates/core/tests/search_query.rs`

**Interfaces — Consumes:** `text::fold`. **Produces:**
```rust
pub struct Item<'a> {
    pub name: &'a str,                  // đã fold
    pub path: &'a dyn Fn() -> String,   // đã fold, tính từ thư mục đang tìm, gồm cả tên; chỉ gọi khi cần
    pub size: u64, pub modified_ms: i64, pub folder: bool,
}
#[derive(Clone, PartialEq, Default)] pub struct Query;
impl Query {
    pub fn parse(text: &str, now_ms: i64) -> Result<Query, SfeError>; // lỗi: ErrorCode::Invalid
    pub fn is_empty(&self) -> bool;
    pub fn matches(&self, item: &Item) -> bool;
    pub fn narrows(&self, older: &Query) -> bool;   // mọi mục khớp self chắc chắn khớp older
    pub(crate) fn anchor(&self) -> Option<&str>;    // chuỗi tên dài nhất bắt buộc phải có
}
// win.rs, theo giờ máy
pub(crate) fn local_midnight_ms(year: i32, month: u32, day: u32) -> Option<i64>; // None nếu ngày không có thật
pub(crate) fn local_date(ms: i64) -> (i32, u32, u32);
```
Câu tìm là danh sách nhóm ghép "và"; mỗi nhóm là các vế ghép "hoặc"; mỗi vế có cờ phủ định và một hay nhiều điều kiện (`file:abc` là hai điều kiện).

- [ ] **Step 1: Viết test**, với `hit(query, name, size, age_days, folder) -> bool` và `NOW = 1_800_000_000_000`:
```rust
assert!(hit("ke hoach", "Hoạch định kế.docx", 1, 0, false));       // và, bất kỳ thứ tự
assert!(!hit("\"ke hoach\"", "Hoạch định kế.docx", 1, 0, false));
assert!(hit("\"ke hoach\"", "Kế hoạch 2026.docx", 1, 0, false));
assert!(hit(".doc|.pdf", "a.pdf", 1, 0, false));
assert!(hit("bao cao .doc | .pdf", "báo cáo.pdf", 1, 0, false));
assert!(!hit("bao cao .doc | .pdf", "khác.pdf", 1, 0, false));      // | ghép trước dấu cách
assert!(!hit("bao !nhap", "bao cao nháp.txt", 1, 0, false));
assert!(hit("*.jpg", "A.JPG", 1, 0, false) && !hit("*.jpg", "a.jpg.txt", 1, 0, false));
assert!(hit("anh?.png", "Ảnh1.png", 1, 0, false));
assert!(hit("ext:docx;pdf", "a.PDF", 1, 0, false) && !hit("ext:pdf", "a.pdf", 0, 0, true));
assert!(!hit("ext:gitignore", ".gitignore", 1, 0, false));          // như Path::extension
assert!(hit("size:>10mb", "a", 10_485_761, 0, false) && !hit("size:>10mb", "a", 10_485_760, 0, false));
assert!(hit("size:1mb..5mb", "a", 1_048_576, 0, false) && hit("size:1mb..5mb", "a", 5_242_880, 0, false));
assert!(!hit("size:<1mb", "a", 0, 0, true) && !hit("!size:<1mb", "a", 0, 0, true)); // thư mục không bao giờ khớp
assert!(hit("dm:7days", "a", 1, 6, false) && !hit("dm:7days", "a", 1, 8, false));
assert!(hit("file:", "a", 1, 0, false) && !hit("file:", "a", 0, 0, true));
assert!(hit("folder:abc", "abc", 0, 0, true) && !hit("folder:abc", "abc", 1, 0, false));
for unfinished in ["", " ", "|", "!", "size:", "size:>", "size:1mb..", "dm:", "ext:", "\""] {
    assert!(Query::parse(unfinished, NOW).unwrap().is_empty(), "{unfinished}");
}
assert!(hit("\"ke ho", "Kế hoạch.txt", 1, 0, false));               // chưa đóng ngoặc: lấy tới hết câu
for bad in ["size:abc", "size:5mb", "size:>5parsec", "dm:2026-13", "dm:2026-02-30", "abc:1", "a<b"] {
    assert_eq!(Query::parse(bad, NOW).unwrap_err().code, ErrorCode::Invalid, "{bad}");
}
```
  - `matches_paths`: `docs\ke` với đường dẫn `docs\ke hoach.txt` → khớp, với tên `ke.txt` ở `anh\ke.txt` → không; `docs/ke` như `docs\ke`; `docs\*.pdf` khớp `docs\a.pdf` và `x\docs\a.pdf`; câu không có `\` thì `path` không được gọi (hàm `path` của test `panic!`).
  - `dates_use_local_days`: mốc lấy từ `local_midnight_ms`: `dm:today`, `dm:yesterday` đúng ở mili giây đầu và cuối ngày; `dm:2026-12` gồm 01/12 00:00, không gồm 01/01/2027 00:00; `dm:>2026-01-15` bắt đầu từ 16/01, `dm:>=2026-01-15` từ 15/01, `dm:2026-01-01..2026-01-15` gồm trọn ngày 15.
  - `narrowing_is_safe`: với mọi cặp trong 25 câu mẫu (có `!`, `|`, mẫu, `size:`, `\`, chuỗi nối dài) và 200 tên sinh cố định, `new.narrows(old)` thì mọi mục khớp `new` cũng khớp `old`; riêng `"ke"`→`"ke h"`, `"ke"`→`"ke ext:pdf"` phải là `true`, `"!ke"`→`"!keo"` phải là `false`.
- [ ] **Step 2:** `cargo test -p sfe-core --test search_query` → FAIL.
- [ ] **Step 3:** Viết `query.rs`. Quy tắc:
  - `size:` cần `>`, `>=`, `<`, `<=` hoặc khoảng; đơn vị b, kb, mb, gb, tb, không ghi là byte. `dm:` nhận `today`, `yesterday`, `Ndays|weeks|months|years` (cả số ít; tuần 7, tháng 30, năm 365 ngày; tính lùi từ `now_ms`), `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, kèm so sánh và khoảng.
  - Mẫu có `\` khớp cả đường dẫn hoặc phần bắt đầu sau một dấu `\` bất kỳ; `*` đi qua được `\`.
  - `narrows` chỉ `true` khi mỗi nhóm cũ có nhóm mới cùng vị trí bằng nó, hoặc cả hai là một vế khẳng định gồm đúng một chuỗi tên và chuỗi mới chứa chuỗi cũ; nhóm thêm vào cuối được phép.
  - Lỗi: `Không hiểu điều kiện "{token}". Ví dụ: ke hoach ext:docx size:>1mb dm:7days`.
- [ ] **Step 4:** Chạy lại → PASS. Commit `feat(core): Everything-style name query`.

### Task 3: Cây nhớ thêm file ẩn, liên kết, file đám mây
**Files:** Modify `crates/core/src/space/{tree,scan,watch,layout,mod}.rs`; Test `crates/core/tests/{space_scan,space_watch,space_tiles}.rs`, test trong `tree.rs`

**Interfaces — Produces** (`tree`, `Tree`, `Node`, `ROOT`, `Space::lock` đổi thành `pub(crate)`):
```rust
pub(crate) const HIDDEN: u8 = 4; pub(crate) const LINK: u8 = 8;
pub(crate) const CLOUD: u8 = 16; pub(crate) const GONE: u8 = 32;
impl Tree {
    pub(crate) fn children(&self, id: u32) -> impl Iterator<Item = u32>;     // bỏ qua LINK, cho Bản đồ và `child`
    pub(crate) fn all_children(&self, id: u32) -> impl Iterator<Item = u32>; // gồm LINK, cho việc so khi theo dõi
    pub(crate) fn disk_size(&self, id: u32) -> u64;                          // CLOUD là 0; Bản đồ và SpaceRow dùng số này
}
```
Quy ước cho Task 4, 5: `id` không bao giờ được dùng lại, con luôn lớn hơn cha, tên của một `id` không đổi. Mục bị xóa hay đổi tên (kể cả chỉ đổi hoa thường) thì nó và mọi mục bên trong mang `GONE`, tên mới nhận `id` mới. `path_of` và `row` trả `None` với `GONE`.

- [ ] **Step 1: Viết test**
  - `links_are_kept_but_not_entered`: junction trong thư mục → cây có nút `LINK | DIR` không có con; tổng `size`, `files` của gốc không đổi; `tiles` không có ô cho nó.
  - `a_path_through_a_link_is_not_found`: `find(junction)` và `find(junction\con)` → `None`, để nơi gọi đọc mới.
  - `cloud_files_keep_their_size` (dựng `Tree` tay): file `CLOUD` 500 byte → `node.size == 500`, `disk_size == 0`, `SpaceRow.size == 0`, tổng của cha không tăng.
  - `hidden_is_remembered`: `attrib +h` một file → có `HIDDEN`.
  - `renamed_items_get_a_new_id`: đổi `a.txt` thành `A.TXT`, rồi đổi tên thư mục chứa nó → `path_of(id cũ)` là `None` ở cả hai lần, `id` mới lớn hơn mọi `id` trước.
- [ ] **Step 2:** `cargo test -p sfe-core space` → các test mới FAIL.
- [ ] **Step 3:** Sửa code. `Node` vẫn tối đa 40 byte.
- [ ] **Step 4:** `cargo test -p sfe-core` → PASS, mọi test cũ của Bản đồ giữ nguyên giá trị mong đợi. Commit `feat(core): remember hidden, linked and cloud items in the tree`.

### Task 4: Chỉ mục tên
**Files:** Create `crates/core/src/search/index.rs`; Modify `search/mod.rs`; Test trong `index.rs`

**Interfaces — Consumes:** `Query`, `Item`, `Tree` và các cờ, `listing::SortKey`, `text::{fold, sort_key}`. **Produces:**
```rust
pub(crate) struct Index;
impl Index {
    pub(crate) fn new() -> Self;
    /// Thêm tối đa `limit` nút chưa có; trả số nút còn lại.
    pub(crate) fn extend(&mut self, tree: &Tree, limit: usize) -> usize;
    /// Đổi thư mục đang tìm, và tính lại dấu "trong vùng", "ẩn", "đã mất" cho mọi nút.
    pub(crate) fn mark(&mut self, tree: &Tree, scope: u32);
    pub(crate) fn len(&self) -> usize;
    /// Các mục khớp theo thứ tự `id`: (hiện, ẩn). `among` là kết quả cũ để lọc tiếp; `None` là mọi nút từ `from`.
    pub(crate) fn search(&self, tree: &Tree, query: &Query, from: u32, among: Option<&[u32]>) -> (Vec<u32>, Vec<u32>);
    /// Tính sẵn thứ tự của một cột cho cả cây; `forget_orders` khi cây đổi.
    pub(crate) fn prepare_order(&mut self, tree: &Tree, key: SortKey);
    pub(crate) fn forget_orders(&mut self);
    pub(crate) fn sort(&self, tree: &Tree, ids: &mut Vec<u32>, key: SortKey, desc: bool);
    /// Thư mục chứa, tính từ thư mục đang tìm; ngay trong đó thì là "".
    pub(crate) fn folder_of(&self, tree: &Tree, id: u32) -> String;
}
```
- [ ] **Step 1: Viết test** trên `Tree` dựng tay
  - `finds_names_at_every_level`; thư mục đang tìm không tự có trong kết quả; đổi `scope` sang thư mục con chỉ còn mục bên trong; `GONE` không ra.
  - `hidden_is_relative_to_the_scope`: `AppData(ẩn)\x\a.txt`: tìm từ gốc → `a.txt` ở nhóm ẩn; tìm từ `AppData` → nhóm hiện; `.git(ẩn)\b` bên trong vẫn ẩn.
  - `odd_names_are_safe`: tên NFD `Ke\u{302}\u{301} hoa\u{323}ch`, emoji, UTF-16 lẻ `[0xD800]`, tên 255 ký tự → `ke hoach` tìm thấy tên đầu, không panic; chuỗi tìm không khớp vắt qua hai tên cạnh nhau (`ab`, `cd` với câu `bc` → 0).
  - `extending_in_steps_gives_the_same_answer`: thêm từng 7 nút và thêm một lần cho cùng kết quả; `search` với `among` bằng tìm lại từ đầu cho mọi cặp `narrows`.
  - `sorts_like_the_folder_list`: cùng 200 tên và ngày, dung lượng, so với `Listing` trên thư mục thật, đủ 3 cột và 2 chiều, có và không có `prepare_order` → thứ tự tên trùng nhau.
- [ ] **Step 2:** `cargo test -p sfe-core search::index` → FAIL.
- [ ] **Step 3:** Viết code:
  - Tên đã fold nằm trong một `String`, ngăn nhau bằng `\0`, kèm `Vec<u32>` vị trí cuối; vị trí trong mảng là `id`. Dấu của mỗi nút là một byte. Tên toàn ASCII đi đường nhanh, không qua NFD.
  - `search`: chia đều `id` cho `available_parallelism().min(8)` luồng bằng `std::thread::scope`. Có `anchor` và không có `among` thì dùng một lượt `match_indices` trên cả đoạn văn bản rồi đi tới `id` tương ứng, chỉ gọi `matches` cho các tên trúng; không có thì xét từng mục.
  - `sort`: đã có thứ tự tính sẵn và hơn 50.000 mục thì đánh dấu bằng bitmap rồi đi theo thứ tự đó; còn lại tính khóa và sắp xếp trực tiếp. Thư mục luôn đứng trước. Khóa sắp xếp của cả cây nằm chung một bộ đệm và được trả lại ngay sau `prepare_order`.
- [ ] **Step 4:** Chạy lại → PASS.
- [ ] **Step 5:** Thêm test `#[ignore] two_million_names` trong `index.rs`: cây 2 triệu mục sinh trong RAM (20 mục mỗi thư mục, tên 12 đến 40 ký tự, một phần ba có dấu), in và kiểm: `ke`, `hoach`, `e`, `*.pdf`, `ext:pdf size:>1mb`, `file:` đều dưới 50 ms tính cả sắp xếp theo tên; `docs\ke` dưới 150 ms; tổng `capacity` của cây và chỉ mục dưới 320 MB. Mỗi câu lấy trung vị 5 lần.
  Chạy: `cargo test -p sfe-core --release two_million_names -- --ignored --nocapture` → PASS. Không đạt thì dừng lại báo người dùng kèm số đo, không nới mục tiêu. Commit `feat(core): in-memory name index`.

### Task 5: Phiên tìm kiếm
**Files:** Create `crates/core/src/search/session.rs`; Modify `search/mod.rs`, `space/scan.rs` (trường `index: Mutex<Option<Index>>` trong `Space`), `listing.rs` (`Row` thêm `folder: Option<String>`, Danh sách để `None`); Test `crates/core/tests/search_session.rs`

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
    /// `view.query` sai cú pháp thì coi như trống; `set_view` mới báo lỗi.
    pub fn open(space: Arc<Space>, scope: u32, view: SearchView, on_event: impl Fn(SearchEvent) + Send + Sync + 'static) -> Arc<Search>;
    pub fn set_view(&self, view: SearchView) -> Result<u64, SfeError>; // lỗi thì giữ kết quả cũ
    pub fn page(&self, start: u32, len: u32) -> Page;
    pub fn ids_in(&self, start: u32, end: u32) -> Vec<u32>;
    pub fn visible(&self, ids: &[u32]) -> Vec<u32>;
    pub fn names_of(&self, ids: &[u32]) -> Vec<String>;
    pub fn path_of(&self, id: u32) -> Option<PathBuf>;
    pub fn space(&self) -> &Arc<Space>;
    pub fn close(&self); // dừng luồng riêng, không đụng tới Space
}
```
`Row.size` của tìm kiếm là dung lượng thật, kể cả file đám mây; `cloud_only` theo cờ `CLOUD`. `read` là số nút trong vùng đang tìm.

- [ ] **Step 1: Viết test** trên thư mục tạm, helper `wait(rx, |status| …)` tối đa 5 giây
  - `results_arrive_then_finish`: `Done` với đúng `total`; `row.folder` là `Docs\Quý 1`; câu trống → `total == 0` nhưng `read` vẫn tăng.
  - `a_bad_query_keeps_the_results`: `set_view("size:abc")` → `Invalid`, `page` như trước.
  - `hidden_matches_are_counted`: `show_hidden == false` → `hidden == 1`; bật lên → `hidden == 0`, `total` tăng 1.
  - `changes_show_up`: thêm file khớp → `total` tăng, `id` các mục cũ giữ nguyên; xóa file → `path_of(id)` là `None`, `visible(&[id])` rỗng.
  - `searches_only_inside_the_scope`: cây của gốc, `scope` là thư mục con.
  - `reopening_reuses_the_index`: mở phiên thứ hai trên cùng `Space` → sự kiện đầu đã là `Done`.
  - `close_is_final`: sau `close()` thêm file → không có sự kiện trong 1 giây.
  - `stop_reports_stopped`; tràn bộ đệm theo dõi (`SpaceEvent::Stale`) → `stale == true`; gốc bị xóa → `Failed`.
- [ ] **Step 2:** `cargo test -p sfe-core --test search_session` → FAIL.
- [ ] **Step 3:** Viết `session.rs`. Người nghe của `Space` chỉ đánh thức luồng riêng, không tính toán trong đó. Luồng riêng mỗi lượt: `extend` từng 16.384 nút để không giữ khóa cây lâu, tìm trong phần mới, sắp xếp, phát `Status`. Lượt đầu chạy ngay; các lượt sau cách nhau `max(250 ms, 4 × thời gian lượt trước)`, để câu khớp hàng triệu mục không làm chậm việc đọc. Khi `Done` thì `prepare_order` cho cột đang dùng. `Changed` → `extend`, `mark`, `forget_orders`, tìm lại từ đầu. `set_view` lọc tiếp khi `narrows`, cùng phiên bản cây; chỉ đổi cột thì chỉ sắp xếp lại.
- [ ] **Step 4:** Chạy lại 5 lần liên tiếp → PASS cả 5. Commit `feat(core): live search session`.

### Task 6: Lệnh Tauri
**Files:** Create `src-tauri/src/search.rs`; Modify `src-tauri/src/{commands,space,main}.rs`; Test trong `search.rs`, `space.rs`

**Interfaces — Consumes:** `Search`, `Spaces` và cách cấp số thứ tự mở/đóng của Bản đồ, `same_folder`. **Produces:**
```rust
pub enum Source { Folder(Arc<Listing>), Found(Arc<Search>) } // page, path_of, ids_in, visible, names_of; ids_of của Found trả rỗng
#[serde(rename_all = "camelCase")]
pub struct SearchOpened { session: u32, reused: bool, gap: bool }
search_open(path: String, force: bool, view: SearchView, on_event: Channel<SearchEvent>) -> SearchOpened
search_set_view(session: u32, view: SearchView) -> u64
search_stop(session: u32) -> ()
close_dir(session)   // với Found: Search::close rồi trả cây như space_close
```
`rows`, `row_path`, `ids_in`, `visible_ids`, `names_of`, `open_item`, `show_context_menu`, `start_drag`, `read_range` nhận cả hai loại phiên. `open_dir` chỉ đóng phiên `Folder` cũ, `search_open` chỉ đóng phiên `Found` cũ. Sau menu trả `Invoked` trên `Found`: gọi `Space::refresh` cho từng `id`.

- [ ] **Step 1: Viết test**
  - `search_and_map_share_one_tree`: mở Bản đồ xong, `search_open` cùng thư mục và thư mục con → cùng `Arc<Space>`, `reused == true`; ngược lại từ tìm kiếm sang Bản đồ cũng vậy; `force` → cây mới, câu tìm giữ nguyên.
  - `a_late_close_does_not_stop_the_new_screen`: cấp số cho lệnh đóng phiên 1 rồi lệnh mở phiên 2, chạy theo thứ tự ngược → cây vẫn được theo dõi (thêm file có sự kiện); lặp 20 vòng tìm kiếm, đóng, Bản đồ, đóng.
  - `keeps_a_finished_tree_only`: đóng khi đọc xong, mở lại trước `keep` → `reused`, `gap`; quá `keep` (100 ms trong test) → cây được trả (`Weak::upgrade` là `None`); đóng khi đang đọc → trả ngay.
  - `opening_a_folder_keeps_the_search`: `open_dir` khi có phiên `Found` → phiên `Found` còn dùng được, và ngược lại.
  - `menu_needs_one_folder`: chọn hai `x.txt` khác thư mục → `Unsupported` với `MIXED_FOLDERS`; tên `note.txt.` → `Unsupported` như hiện nay; `id` đã `GONE` → `NotFound`.
- [ ] **Step 2:** `cargo test -p smart-file-explorer` → FAIL.
- [ ] **Step 3:** Viết code, đăng ký 3 lệnh trong `main.rs`.
- [ ] **Step 4:** `cargo test --workspace` → PASS. Commit `feat(app): search commands on the shared tree`.

### Task 7: Tải kết quả ở giao diện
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
// Row thêm: folder?: string | null
// useSearch.ts; path là undefined khi không tìm: không gọi lệnh nào
interface SearchApi extends ListingApi { status?: SearchStatus; opened?: SearchOpened; queryError?: string; stop(): void }
function useSearch(ipc: Ipc, path: string | undefined, view: SearchView): SearchApi;
```
`usePages` là phần giữ trang, thử lại và bỏ câu trả lời cũ tách từ `useListing`; `useListing` giữ nguyên chữ ký và hành vi. `reload()` của tìm kiếm mở lại với `force = true`.

- [ ] **Step 1: Viết test**
  - `không tìm thì không gọi lệnh`: `path` rỗng → `searchOpen` 0 lần.
  - `chỉ gửi câu mới nhất`: giữ câu trả lời của `searchSetView`, gõ `k`, `ke`, `ke h`, `ke ho` → đúng 2 lần gọi: `k` và `ke ho`; các dòng hiện ra thuộc `ke ho`.
  - `câu sai giữ kết quả`: `searchSetView` lỗi `Invalid` → `queryError` có nội dung, các dòng cũ còn; gõ lại đúng → `queryError` mất.
  - `rời tìm kiếm`: `closeDir` gọi một lần, kể cả khi `searchOpen` trả lời sau khi đã rời; sự kiện muộn bị bỏ.
  - `reload`: `searchOpen` với `force === true` và câu đang gõ.
- [ ] **Step 2:** `npx vitest --run src/search` trong `ui` → FAIL.
- [ ] **Step 3:** Viết code. `setView` của cả hai màn: mỗi lúc một lời gọi, trong lúc chờ chỉ nhớ câu mới nhất.
- [ ] **Step 4:** `npx vitest --run` → PASS, các test cũ của `useListing` không sửa. Commit `feat(ui): paged search results`.

### Task 8: Ô tìm và màn kết quả
**Files:** Create `ui/src/search/{SearchBox,SearchStatus,SearchHints}.tsx`; Modify `ui/src/{App.tsx,app.css}`, `ui/src/nav/{TopBar.tsx,useHistory.ts}`, `ui/src/listing/FileTable.tsx`; Test `ui/src/App.search.test.tsx`

**Interfaces — Consumes:** `useSearch`. **Produces:**
```ts
// useHistory: mỗi chỗ là một Place; push, back, forward như cũ
interface Place { path: string; search?: { query: string; top?: number; id?: number } }
update(search: Place["search"]): void;   // sửa chỗ hiện tại, không thêm bước Quay lại
// FileTable thêm
showFolder?: boolean; onReveal?(row: Row): void;
// SearchBox
interface SearchBoxProps { folder: string; query: string; error?: string; focusRequest: number;
  onQuery(q: string): void; onDown(): void; onClose(): void }
```
Đang tìm khi `place.search` có giá trị. App chọn `rows = place.search ? found : listing`, còn chọn mục, menu, kéo, chi tiết dùng chung code hiện có.

- [ ] **Step 1: Viết test**
  - `Danh sách không tìm`: mở app, đi lại, lọc, F5 → `searchOpen` 0 lần.
  - `Ctrl K mở tìm kiếm`: `searchOpen` với đường dẫn đang mở, con trỏ ở ô "Tìm trong x"; nút Tìm làm như vậy; ô trống → thấy ví dụ `ext:docx`, không có dòng nào.
  - `Esc`: đóng tìm kiếm, `closeDir` gọi một lần, về Danh sách; khi Cài đặt đang mở thì chỉ đóng Cài đặt; khi đang gõ đường dẫn thì chỉ bỏ phần gõ; `isComposing` thì không làm gì (Enter cũng vậy).
  - `mở thư mục rồi Quay lại`: bấm đúp thư mục trong kết quả → `openDir` thư mục đó; Quay lại → `searchOpen` cùng đường dẫn, cùng câu; `reused` thì cuộn về `top` và chọn lại `id`, không `reused` thì không chọn gì.
  - `mở thư mục chứa`: bấm ô Thư mục và Ctrl Enter → sang thư mục cha, file được chọn.
  - `mũi tên xuống từ ô tìm`: chọn kết quả đầu; Enter mở nó.
  - `menu`: `showContextMenu` trả `invoked` khi đang tìm → `openDir` và `searchOpen` không gọi thêm; lỗi `MIXED_FOLDERS` hiện ở dòng trạng thái.
  - `F5` khi đang tìm → `searchOpen` với `force`; `Ctrl F` → con trỏ về ô tìm; Danh sách, Bản đồ → rời tìm kiếm; Ctrl K ở Bản đồ → tìm trong thư mục Bản đồ đang xem.
  - `trạng thái`: từng chuỗi ở Step 3; bấm Dừng gọi `searchStop`; bấm Hiện bật hiện file ẩn.
- [ ] **Step 2:** `npx vitest --run src/App.search.test.tsx` → FAIL.
- [ ] **Step 3:** Viết code. Ô tìm thay chỗ ô lọc; lỗi câu tìm hiện ngay dưới ô (`role="alert"`). Cột: Tên, Thư mục, Sửa lần cuối, Loại, Dung lượng; dưới 760 px ẩn ngày và loại. Ô Thư mục là nút, thư mục đang tìm ghi `.`. Chữ:
  - Đang đọc: `Đang đọc… {read} mục, {total} kết quả` + nút `Dừng`
  - Xong: `{total} kết quả trong {read} mục`; thêm ` và {hidden} mục ẩn` + nút `Hiện`; thêm `, {n} thư mục không đọc được`
  - Dừng: `Đã dừng, kết quả có thể thiếu. {total} kết quả`
  - `gap`: `Đọc lúc {HH:mm}, F5 để đọc lại`; `stale`: `Có thể đã cũ, F5 để đọc lại`
  - Không có dòng nào: `Không có mục nào khớp “{query}”`, đang đọc thì `Đang đọc, chưa thấy mục nào khớp`
  - Lỗi đọc thư mục: thông báo kèm nút `Thử lại` và `Lên thư mục cha`
- [ ] **Step 4:** `npx vitest --run` và `npm run build` → PASS. Commit `feat(ui): search inside the open folder`.

### Task 9: Đo và kiểm tra thật
**Files:** Create `scripts/gate-search.mjs`; Modify `docs/superpowers/specs/2026-12-25-folder-search-design.md`
- [ ] **Step 1:** Viết `gate-search.mjs` theo mẫu `gate-scroll.mjs`, trên thư mục mẫu 100k: Ctrl K, gõ `bao cao`, đo tới dòng kết quả đầu (dưới 300 ms); đọc xong, gõ thêm từng chữ, đo trung vị từ phím tới khi các dòng đổi (in ra, không đặt ngưỡng); Esc, chờ 5 phút 10 giây, RAM dưới 300 MB. Cờ `--no-idle` bỏ phần chờ khi chạy thử.
- [ ] **Step 2:** Chạy cùng lúc `cargo test --workspace` và `npx vitest --run` (trong `ui`) → PASS. Sau đó `npm run build` và build release.
- [ ] **Step 3:** Chạy lần lượt, không kèm việc nặng khác để số đo đáng tin: `two_million_names`, `gate-scroll.mjs`, `gate-space.mjs`, `gate-search.mjs`, `check-sandbox.mjs` → đều đạt.
- [ ] **Step 4:** Trong app thật: tìm ở Tải xuống và `D:\WorkSpace`, ghi thời gian đọc hết (dưới 3 giây, dưới 20 giây), RAM lúc cao nhất; mở file, mở thư mục chứa, Quay lại, F5, Dừng; gõ câu có dấu bằng bộ gõ tiếng Việt; tìm ở thư mục OneDrive nếu có, xác nhận file trên mây không bị tải về; xem theme sáng và tối.
- [ ] **Step 5:** Với file mẫu trong thư mục tạm: chọn hai `x.txt` ở hai thư mục, bấm phải → không có menu, thấy lý do. Kéo hai file đó vào File Explorer cần người dùng làm bằng chuột: cả hai bản sao phải đúng nội dung. Sai thì cho `start_drag` từ chối bằng `same_folder`.
- [ ] **Step 6:** Ghi số đo thật và phần chưa thử vào spec, gửi ảnh chụp màn hình. Commit `docs: folder search measurements`.
