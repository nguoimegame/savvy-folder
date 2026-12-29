# File cài .exe cho Windows (SYS-16)

Ngày 29/12/2026. Người dùng cần một file bấm đúp là cài, thay cho zip kèm `install.ps1` (SYS-6), và đã chọn `.exe` bằng NSIS.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **NSIS với script riêng (chọn)** | Tải 2,4 MB; đóng đúng thư mục `scripts/package.ps1` tạo ra; một file có nhiều ngôn ngữ | Tự giữ một script NSIS |
| `tauri bundle` | Có sẵn script | Tải thêm Tauri CLI; phải khai báo lại hai file `.exe` phụ và `extensions/`; vẫn phải viết phần dọn registry |
| `.msi` bằng WiX | Hợp với công ty triển khai hàng loạt | Tải 41 MB; cài theo người dùng và nhiều ngôn ngữ đều rắc rối hơn |

## Cách làm

| Phần | Cách làm |
|---|---|
| Tạo file | `scripts/setup.ps1` tải NSIS, đối chiếu SHA-256, vẽ hình bên trái từ biểu tượng app, biên dịch `scripts/setup.nsi` |
| Cài | Vào `%LOCALAPPDATA%\Programs\SavvyFolder`, không cần quyền quản trị; lối tắt trong Start; mục gỡ trong Cài đặt của Windows |
| Cài đè | Cùng chỗ với bản cài bằng zip. Thay cả `extensions/` để không sót file cũ; bỏ `install.ps1`, `uninstall.ps1` |
| App đang chạy | Hỏi đóng app trước khi chép. Cài im lặng (`/S`) thì dừng với mã 2, chưa đổi gì |
| Thiếu WebView2 (SYS-20) | Chép file xong thì kiểm registry và file thật của WebView2. Thiếu thì hỏi có mở link tải của Microsoft không. Không chặn việc cài; cài im lặng thì không hỏi, mã thoát vẫn 0 |
| Gỡ | Chỉ xóa file trình cài đã chép. Trả lại File Explorer nếu khóa registry đang trỏ đúng vào bản này. Giữ thiết lập của người dùng |
| Ngôn ngữ | Theo Windows, với các ngôn ngữ NSIS có sẵn; còn lại là tiếng Anh. Các câu riêng của app chỉ có tiếng Việt và tiếng Anh |

## Không làm

- Ký số: cần mua chứng chỉ. Chưa ký thì SmartScreen có thể cảnh báo.
- Tự tải và chạy bộ cài WebView2: trình cài chưa ký số mà tải rồi chạy file khác thì dễ bị phần mềm diệt virus chặn. Kèm sẵn bộ cài thì file nặng thêm 2 MB cho mọi người, trong khi Windows 11 thường đã có WebView2.
- Tự cập nhật: app cam kết không tự nối mạng.
- Chọn thư mục cài trong cửa sổ: gỡ có xóa thư mục `extensions`, không nên cài lẫn vào thư mục khác. Dòng lệnh vẫn có `/D=`.
