# Mạng và hệ thống (nhóm 8: SYS-1 đến 6, phần còn lại của NAV-6)

- Trang "Máy này" và "Mạng" duyệt qua Shell (tiến trình phụ): điện thoại, máy ảnh, máy trong mạng, FTP (gõ `ftp://`). Mở mục, chép về Tải xuống; thư mục có thật trên đĩa thì sang Danh sách. Chỉ mở/chép được mục đã liệt kê.
- Gắn và ngắt ổ mạng bằng hộp thoại của Windows. Ổ mạng hiện dung lượng nếu máy chủ trả lời trong 1 giây.
- Cài đặt có nút đặt app làm mặc định cho thư mục, ổ đĩa, Win E (HKCU, không cần quyền quản trị, có nút trả lại).
- Chưa là mặc định thì hiện một dải nhắc dưới thanh địa chỉ: nói sẽ đổi gì, nút "Đặt làm mặc định", "Để sau" (im 7 ngày), "Không nhắc lại". Đặt xong thì chỉ cách thử và cách trả lại. Không tự đổi khi người dùng chưa bấm. Chọn dải thay vì hộp thoại để không chặn việc đang làm.
- "Là mặc định" nghĩa là thư mục, ổ đĩa và Win E đều trỏ tới đúng file exe đang chạy; app khác giành lại một thứ hay app chuyển chỗ thì nhắc lại. Không đọc được registry thì không nhắc.
- Bộ cài: `scripts/package.ps1` ra zip kèm `install.ps1`/`uninstall.ps1`. Chưa dùng `tauri bundle` vì cần cài thêm `tauri-cli` và tải NSIS.
- Giới hạn: không tải lên điện thoại hay FTP từ trong app.
