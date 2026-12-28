---
name: add-app-command
description: Use when adding or changing a feature in this repo that crosses Rust and React - a Tauri command, an Ipc method, a context-menu item, a shortcut, a file operation, or anything that calls the Windows Shell.
---

# Thêm lệnh vào app

Rust giữ dữ liệu, React chỉ vẽ. Giao diện gửi `session` + `ids`; Rust tự đổi ra đường dẫn.

## Các chỗ phải sửa, theo thứ tự

| # | File | Việc |
|---|---|---|
| 1 | `crates/core/src/<module>.rs`, `crates/core/tests/<module>.rs` | Logic thuần, không phụ thuộc Tauri, kèm test |
| 2 | `src-tauri/src/<module>.rs` | `#[tauri::command]`, trả `Result<T, SfeError>` |
| 3 | `src-tauri/src/main.rs` | Thêm vào `generate_handler!`; module mới thì thêm `mod`, state mới thì thêm `.manage(...)` |
| 4 | `ui/src/ipc.ts` | Thêm vào **cả hai**: `interface Ipc` và đối tượng gọi `invoke("ten_lenh", { ... })` |
| 5 | `ui/src/listing/fakeIpc.ts` | Bản giả của method mới; thiếu thì `tsc` và test giao diện hỏng |
| 6 | `ui/src/app/` hoặc component theo khu vực | Việc vào hook hợp với nó (`useActions` cho mục đang chọn); lệnh vào `commands.ts`; phím vào `useShortcuts.ts`; hộp thoại thêm một dòng ở `useDialogs.ts` và vẽ ở `Dialogs.tsx`. `App.tsx` chỉ là bố cục |
| 7 | `ui/src/App.<khu-vuc>.test.tsx` | Test qua `<App ipc={fakeIpc([...])} />` |

Thêm tùy loại:
- Mục trong menu chuột phải: `ui/src/menu/commands.ts` (`ITEM_COMMANDS` hoặc `BLANK_COMMANDS`), để ẩn được trong Cài đặt.
- Phím tắt: `ACTIONS` trong `ui/src/nav/hotkeys.ts`.
- Công cụ cho AI (`sfe mcp`): `crates/core/src/actions/`, test ở `crates/cli/tests/mcp.rs`, tài liệu `docs/extending/ai.md`. Chỉ đọc; đường dẫn qua `caller.check`.

Tham số trong `invoke` là camelCase (`maxSide`), Rust nhận snake_case (`max_side`). Struct trả về cần `#[serde(rename_all = "camelCase")]`.

## Mẫu

```rust
#[tauri::command]
pub async fn convert_images(sessions: State<'_, Sessions>, session: u32, ids: Vec<u32>, format: String) -> Result<String, SfeError> {
    let paths = sessions.shell_paths(session, &ids)?; // từ chối tên dễ nhầm và mục trong ZIP
    blocking(move || work(&paths, &format)).await     // mọi việc chạm đĩa
}
```

`Sessions` nằm ở `src-tauri/src/sessions.rs`; `blocking`, `on_shell`, `change_settings`, `host_exe` ở `support.rs`; `lock` ở `sfe_core::sync`. Đặt lệnh vào module theo việc (`rows`, `menus`, `preview`, `places`, `window`, `preferences`, `fileops/*`…), không mở lại một file `commands.rs` chung.

## Chọn đúng công cụ

| Cần | Dùng |
|---|---|
| Đường dẫn của mục đang chọn | `sessions.shell_paths`; chép hoặc kéo được cả mục trong ZIP thì `real_paths` |
| Thư mục đang mở | `sessions.shell_dir` (từ chối tên dễ nhầm và bên trong ZIP) |
| Đọc đĩa, chờ tiến trình | `blocking(...)`; ổ mạng đã mất có thể treo rất lâu |
| Gọi menu, hộp thoại của Windows | `on_shell(shell, move \|shell\| ...)` |
| Khóa `Mutex` | `lock(&m)`, không `unwrap()` |
| Tạo, chép, chuyển, đổi tên, xóa file | `files.operator(&window).execute(vec![FileOp...], ...)` trong `src-tauri/src/fileops/`, để có Thùng rác và Ctrl Z |
| Shell, COM, OCR, giải mã ảnh | Một chế độ của `sfe-shell-host`: phía app là `crates/shell/src/<việc>_host.rs` gọi `one_shot::run`, phía kia là `<việc>.rs` dùng `stdio`; để extension lỗi không kéo app theo |
| Sửa cài đặt | `change_settings(\|settings\| ...)`; cần báo lỗi giữa chừng thì `update_settings` |
| So hai đường dẫn, đọc thuộc tính, giờ sửa | `path::same_place`, `attributes::*`, `clock::modified_ms` trong `crates/core`, không viết lại |
| Chạy chương trình ngoài | `Command` với từng tham số riêng, không ghép chuỗi cho shell |

Chữ giao diện và lỗi viết tiếng Việt, câu ngắn. Không nới CSP, `additionalBrowserArgs` hay `capabilities/main.json` để tính năng chạy được: đó là phần cắt mạng của trình xem file.

Xong thì kiểm tra theo skill `verify-app` và ghi tài liệu theo skill `track-feature`.
