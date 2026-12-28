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
| 6 | `ui/src/App.tsx` hoặc component theo khu vực | Giao diện |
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

`Sessions`, `blocking`, `lock` nằm ở `src-tauri/src/commands.rs`.

## Chọn đúng công cụ

| Cần | Dùng |
|---|---|
| Đường dẫn của mục đang chọn | `sessions.shell_paths`; chép hoặc kéo được cả mục trong ZIP thì `real_paths` |
| Đọc đĩa, chờ tiến trình | `blocking(...)`; ổ mạng đã mất có thể treo rất lâu |
| Khóa `Mutex` | `lock(&m)`, không `unwrap()` |
| Tạo, chép, chuyển, đổi tên, xóa file | `FileOp` qua `execute(...)` trong `src-tauri/src/fileops.rs`, để có Thùng rác và Ctrl Z |
| Shell, COM, OCR, giải mã ảnh | Một chế độ của `sfe-shell-host` (`crates/shell`), để extension lỗi không kéo app theo |
| Sửa cài đặt | `update_settings(&data_dir(), ...)` |
| Chạy chương trình ngoài | `Command` với từng tham số riêng, không ghép chuỗi cho shell |

Chữ giao diện và lỗi viết tiếng Việt, câu ngắn. Không nới CSP, `additionalBrowserArgs` hay `capabilities/main.json` để tính năng chạy được: đó là phần cắt mạng của trình xem file.

Xong thì kiểm tra theo skill `verify-app` và ghi tài liệu theo skill `track-feature`.
