# Mạng và hệ thống (nhóm 8: SYS-1 đến 6, phần còn lại của NAV-6)

- Trang "Máy này" và "Mạng" duyệt qua Shell (tiến trình phụ): điện thoại, máy ảnh, máy trong mạng, FTP (gõ `ftp://`). Mở mục, chép về Tải xuống; thư mục có thật trên đĩa thì sang Danh sách. Chỉ mở/chép được mục đã liệt kê.
- Gắn và ngắt ổ mạng bằng hộp thoại của Windows. Ổ mạng hiện dung lượng nếu máy chủ trả lời trong 1 giây.
- Cài đặt có nút đặt app làm mặc định cho thư mục, ổ đĩa, Win E (HKCU, không cần quyền quản trị, có nút trả lại).
- Bộ cài: `scripts/package.ps1` ra zip kèm `install.ps1`/`uninstall.ps1`. Chưa dùng `tauri bundle` vì cần cài thêm `tauri-cli` và tải NSIS.
- Giới hạn: không tải lên điện thoại hay FTP từ trong app.
