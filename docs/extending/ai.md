# Cho AI dùng Smart File Explorer

`sfe mcp` là một máy chủ MCP qua stdio. Giai đoạn này AI **chỉ đọc**: không tạo, sửa, đổi tên hay xóa file.

## Bật

1. Mở app, bấm **Cài đặt**.
2. Bật công tắc AI. Mặc định tắt.
3. Thêm ít nhất một thư mục. AI chỉ đọc được bên trong các thư mục này.
4. Bấm **Chép cấu hình MCP**, dán vào cấu hình MCP của ứng dụng AI:

```json
{ "mcpServers": { "smart-file-explorer": { "command": "C:\\đường\\dẫn\\sfe.exe", "args": ["mcp"] } } }
```

**Quyền riêng tư:** nếu AI chạy trên đám mây, tên và nội dung file nó đọc sẽ rời khỏi máy.

Tắt công tắc hay bỏ thư mục có hiệu lực ngay ở lần gọi kế tiếp, không cần khởi động lại. File `settings.json` hỏng hay không đọc được thì coi như đang tắt.

`sfe.exe` được build bằng `cargo build --release -p sfe-cli`.

## Công cụ

Mọi đường dẫn phải đầy đủ (`C:\...`) và nằm trong một thư mục đã cho phép. Tên tham số lạ là lỗi.

| Công cụ | Tham số | Trả về |
|---|---|---|
| `list_roots` | không | `{ roots }`. Gọi đầu tiên |
| `list_folder` | `path`, `offset` = 0, `limit` = 200 (tối đa 500) | `{ total, items }`, thư mục trước, xếp theo tên, bỏ mục ẩn |
| `file_info` | `path` | một `item` |
| `read_text` | `path`, `offset` = 0, `max_bytes` = 65536 (tối đa 262144) | `{ text, size, truncated, next_offset }` |
| `find_by_name` | `root`, `query`, `limit` = 50 (tối đa 200) | `{ items, stopped_early }` |

`item` là `{ path, name, kind: "file" | "folder", size, modified }`; `modified` theo ISO 8601 (UTC), `size` của thư mục là `null`.

- `read_text`: khi `truncated` là `true`, gọi lại với `offset` = `next_offset`; ghép các đoạn `text` lại đúng bằng file, không mất chữ. Một lần đọc có thể ngắn hơn `max_bytes` vài byte. Đọc được UTF-8, UTF-16 có BOM và windows-1258.
- `find_by_name`: bỏ qua hoa thường và dấu tiếng Việt, tìm cả thư mục con, không đi theo junction hay liên kết. `stopped_early` là `true` khi chạm `limit` hoặc quá 10 giây: hãy thu hẹp `root` hoặc `query`.

## Lỗi

Lỗi trả về dạng kết quả có `isError: true` và nội dung `{ "code", "message" }`; kết nối vẫn dùng tiếp. `message` bằng tiếng Việt.

| `code` | Nghĩa | Nên làm |
|---|---|---|
| `disabled` | Quyền AI đang tắt, hoặc hành động thay đổi file | Nhờ người dùng bật trong Cài đặt |
| `outsideScope` | Đường dẫn ngoài thư mục cho phép, tương đối, có `..`, hoặc dạng `\\?\` | Gọi `list_roots`, dùng đường dẫn bên trong |
| `notFound` | Không có file, thư mục hay công cụ này | Kiểm tra lại bằng `list_folder` |
| `accessDenied` | Windows không cho đọc | Bỏ qua mục này |
| `driveGone` | Ổ đĩa hay ổ mạng không còn | Báo người dùng |
| `cloudOnly` | File chỉ có trên đám mây, app không tự tải | Nhờ người dùng tải về máy |
| `unsupported` | File nhị phân, hoặc không phải file | Dùng `file_info` thay vì `read_text` |
| `invalid` | Sai tham số | Đọc `message`, sửa tham số |
| `io` | Lỗi đọc khác | Thử lại một lần |
