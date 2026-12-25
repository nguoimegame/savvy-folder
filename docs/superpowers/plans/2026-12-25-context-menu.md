# Menu chuột phải: kế hoạch

**Goal:** App tự vẽ menu chuột phải, lệnh của app khác nạp ngầm.
**Spec:** `docs/superpowers/specs/2026-12-25-context-menu-design.md`
**Cách làm:** làm thẳng trong phiên, không commit khi chưa được yêu cầu.

## Review Focus
- Bấm phải liên tiếp nhiều file: không xếp hàng nạp, không chạy lệnh của menu cũ trên file mới.
- Danh sách đọc lại trong lúc menu mở: menu đóng, không chạy trên `id` đã đổi nghĩa.
- Mở file ngay sau khi mở app: không phải chờ extension nạp.
- Esc trong menu ở kết quả tìm kiếm: chỉ đóng menu, không đóng tìm kiếm.
- Icon của extension hỏng hoặc lạ: bỏ icon, vẫn hiện lệnh.

### Task 1: tiến trình phụ (`crates/shell`)
- [x] Test (`tests/menu.rs`): `loads_only_commands_the_app_lacks`, `runs_a_loaded_command`, `refuses_a_released_or_replaced_menu`, `opening_does_not_wait_for_the_menu`, `skips_loads_nobody_waits_for`, `properties_of_a_missing_file_is_not_found`.
- [x] `Request { action: Action, paths, at }`; `Action = List | Show | Load { token } | Invoke { token, id } | Release { token } | Open | Properties`.
- [x] `MenuItem { id, title, separator, disabled, checked, icon: Option<String>, children }`; icon là data URL PNG (`src/icon.rs`).
- [x] `ShellHost::{load(paths) -> LoadedMenu { token, items }, invoke(token, id) -> MenuOutcome, release(token), properties(paths)}`; `open` và `properties` dùng tiến trình thứ hai (`--direct`).

### Task 2: lệnh Tauri
- [x] `menu_load(session, ids)`, `menu_run(session, ids, token, item)`, `menu_release(token)`, `file_properties(session, ids)`; `space_menu_load(session, id)`, `space_menu_run(session, id, token, item)`, `space_properties(session, id)`.

### Task 3: giao diện (`ui/src/menu`)
- [x] `Menu.tsx`: `Menu({ at, label, entries, onClose })`. Test `Menu.test.tsx`: phím, menu con, lật khi sát mép, đóng khi bấm ngoài, trả con trỏ.
- [x] `ItemMenu.tsx`: thêm Thuộc tính, Ứng dụng khác, Menu Windows đầy đủ; nạp, chạy, thả menu. `BlankMenu.tsx` dùng `Menu`.
- [x] Nối vào `App`, `FileTable` (kèm vị trí), `SpaceMap`. Sửa test cũ: đường cũ nằm sau "Menu Windows đầy đủ…".

### Task 4: kiểm tra
- [x] Toàn bộ test Rust và giao diện, build release, `scripts/gate-menu.mjs` đo từ lúc bấm tới lúc vẽ xong; thử trong app thật.
