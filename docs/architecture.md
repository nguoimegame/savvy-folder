# Kiến trúc

Cập nhật 2026-12-28, sau đợt rà soát và dọn lại toàn bộ mã.

## Các phần và chiều phụ thuộc

```
ui (React) ──IPC──> src-tauri (app) ──> crates/shell ──> crates/core
                          │                                  ▲
                          └──────────────────────────────────┤
                                       crates/cli (sfe, MCP) ┘
crates/shell chạy hai nơi: thư viện trong app, và sfe-shell-host.exe (tiến trình phụ)
```

| Phần | Giữ gì | Không được |
|---|---|---|
| `crates/core` | Luật và dữ liệu: liệt kê, tìm kiếm, bản đồ, nhật ký thao tác, cài đặt | Biết đến Tauri, giao diện, COM của Shell |
| `crates/shell` | Mọi việc với Windows Shell, COM, OCR, giải mã ảnh | Giữ trạng thái của app |
| `src-tauri` | Đổi `session` + `id` ra đường dẫn, gọi core và shell | Chứa luật đáng lẽ thuộc core |
| `ui` | Vẽ, phím, chuột | Tự ghép đường dẫn để ra lệnh trên mục đang chọn |

Ba luật giữ app nhanh và an toàn:

1. Rust giữ dữ liệu. Giao diện chỉ xin từng trang dòng và gửi lại `id`.
2. Extension lạ của Windows chạy trong `sfe-shell-host.exe`. Nó treo hay sập thì app vẫn sống.
3. Mọi thay đổi file đi qua `FileOp` và nhật ký, nên có Thùng rác và Ctrl Z.

## Pattern đang dùng

| Pattern | Ở đâu | Để làm gì |
|---|---|---|
| Command + Memento | `core/fileop`: `FileOp`, `Done`, `Journal` | Hoàn tác, làm lại |
| Registry + Strategy | `core/action.rs`, `core/actions/` | Thêm công cụ AI là thêm một `Action` |
| Proxy qua tiến trình | `ShellHost`, `ThumbHost`, `shell/one_shot.rs` | Cách ly Shell, khởi động lại khi hỏng |
| Facade | `Sessions`, `Operator` (`src-tauri/fileops`), `useApp` (UI) | Một cửa vào cho mỗi nhóm việc |
| Repository | `Sessions`, `Spaces` | Giữ các lần mở, tra theo số phiên |
| Observer | `Listing::watch`, `Search`, kênh IPC | Đẩy thay đổi lên giao diện |
| Adapter | `Source` (`sessions.rs`), `PageSource` (`usePages`) | Thư mục và kết quả tìm dùng chung một bảng |
| Dependency injection | `run` trong `fileops/engine.rs`, `ipc` của `<App>` | Test không cần Windows Shell hay Tauri |
| Bảng thay cho rẽ nhánh | `KINDS`, `useDialogs`, `commands.ts` | Thêm loại mới là thêm một dòng |

## Thêm tính năng thì sửa ở đâu

| Muốn thêm | Sửa |
|---|---|
| Lệnh trên mục đang chọn | Module theo việc trong `src-tauri/src`, `ipc.ts`, `ui/src/app/useActions.ts`, `commands.ts` |
| Hộp thoại | Một dòng trong `useDialogs.ts`, phần vẽ trong `Dialogs.tsx`, khung từ `ops/Dialog.tsx` |
| Việc cần Shell | `<việc>.rs` và `<việc>_host.rs` trong `crates/shell`, dùng `stdio` và `one_shot` |
| Thao tác file | Một nhánh `FileOp` trong core; `Operator` lo nhật ký |
| Công cụ AI | Một `Action` trong `crates/core/src/actions` |

Từng bước nằm ở skill `add-app-command`.

## Kết quả đợt rà soát 2026-12-28

Khung lớn đã đúng nên giữ nguyên. Vấn đề nằm ở vài file ôm quá nhiều việc và nhiều luật bị chép lại.

| Trước | Sau |
|---|---|
| `App.tsx` 1577 dòng, một component | 197 dòng bố cục; việc nằm trong `ui/src/app/` |
| `commands.rs` 1154 dòng | 8 module theo việc, cùng `support.rs` |
| `fileops.rs` 1314 dòng | `fileops/`: `engine` không biết Tauri, mỗi nhóm lệnh một file |
| 5 cách gọi `sfe-shell-host` | Một: `one_shot` + `stdio` |
| Hằng thuộc tính file, khóa so đường dẫn, giờ sửa, `lock` chép ở nhiều module | `attributes`, `path::key`, `clock`, `sync` trong core |
| 5 hộp thoại tự dựng khung | `ops/Dialog.tsx` |
| Đọc ghi `localStorage` viết 7 lần | `lib/store.ts` |

TypeScript nay báo lỗi khi có biến hay tham số thừa (`noUnusedLocals`, `noUnusedParameters`).

### Lỗi được sửa nhờ gom luật

- Trang Ảnh có thể tải file chỉ có trên OneDrive về khi vẽ ảnh thu nhỏ. Luật "không đọc file trên mây" nay nằm trong `ThumbHost`, nơi gọi nào cũng được giữ.
- Lệnh tự đặt và "Mở Terminal" có thể chạy nhầm thư mục khi tên kết thúc bằng dấu chấm hay dấu cách. Nay app từ chối.
- Esc không đóng bốn hộp thoại (dọn thư mục, file trùng, so sánh, đổi ảnh) khi con trỏ đã ra ngoài. Nay đóng mọi hộp thoại.
- File nén có mật khẩu mở từ kiểu xem cột nay hỏi mật khẩu thay vì chỉ báo lỗi.

### Cố ý để lại

| Chỗ | Vì sao |
|---|---|
| `useExplorer.ts` (khoảng 450 dòng) | Tab, lịch sử, lựa chọn và chỗ cuộn phải đổi cùng nhau. Tách ra thì các phần lại cầm trạng thái của nhau |
| Các vòng duyệt thư mục riêng (tìm kiếm, bản đồ, file trùng, theo nghĩa) | Khác nhau về giới hạn, về file ẩn và link. Gộp lại phải thêm nhiều cờ |
| `search/natural.ts` | Dài vì là bảng từ và luật, có test riêng |
| `Source` có nhiều `match` hai nhánh | Chỉ có hai loại nguồn; trait sẽ dài hơn |
