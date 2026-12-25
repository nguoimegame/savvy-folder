# Menu chuột phải: bản thiết kế

Ngày 25/12/2026. Trạng thái: **đã duyệt**. Thay mục "Menu chuột phải của Windows" trong `2026-12-25-file-operations-design.md`. Mục ghi *(đề xuất)* là do Claude chọn.

## Mục đích
Bấm phải là thấy menu ngay, và menu trông đồng bộ với app. Trước đây app chờ Windows gom đủ lệnh rồi mới hiện: 80-210 ms mỗi lần, tới 489 ms với loại file mới gặp, thêm tối đa 1,5 giây ngay sau khi mở app.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **App tự vẽ, lệnh của app khác nạp sau (đã chọn)** | Hiện ngay, theo theme, ngắn gọn | Nhiều việc hơn; vài extension chỉ chạy đúng trong menu của Windows |
| Giữ menu Windows, thêm nền tối và chuẩn bị sẵn khi chọn | Ít việc | Bấm phải vào file chưa chọn vẫn chờ; khó đồng bộ giao diện |

## Giao diện
- **File, thư mục:** Mở (khi chọn một mục) · Cắt, Sao chép, Dán vào thư mục này (chỉ một thư mục, ở Danh sách) · Đổi tên (một mục), Xóa · Thuộc tính, Ứng dụng khác ▸, Menu Windows đầy đủ…
- **Ô trên Bản đồ:** như trên, không có Dán và Đổi tên. Ô là chính thư mục đang xem thì không cắt, chép, xóa.
- **Vùng trống:** Dán, Thư mục mới, Tệp văn bản mới.
- Có icon, phím tắt ghi bên phải, theo theme. Không tràn khỏi cửa sổ; dài quá thì cuộn bên trong.
- Phím mũi tên, Home, End, Enter, Esc; mũi tên phải/trái mở và đóng menu con. Đóng xong thì con trỏ về chỗ cũ.
- Bấm ra ngoài, cuộn ra ngoài, đổi cỡ cửa sổ, chuyển sang app khác, hoặc danh sách được đọc lại (`id` đổi nghĩa) thì menu đóng.

**Ứng dụng khác** nạp ngầm từ lúc menu mở. Chưa xong thì ghi "Đang tải…"; các mục khác không xê dịch. Bỏ các lệnh menu của app đã có. Lỗi hay không có lệnh nào thì ghi rõ trong menu con.

**Menu Windows đầy đủ…** là menu trước đây, dành cho lệnh chỉ chạy được ở đó.

## Ràng buộc
- Menu hiện dưới 50 ms kể từ lúc bấm, kể cả ngay sau khi mở app.
- Xóa, Đổi tên, Dán đi theo đường của app để hoàn tác được.
- Chọn lệnh của menu nào thì chạy trên đúng các file của menu đó, dù sau đó menu khác đã được nạp.
- Extension chỉ chạy trong tiến trình phụ. Nạp lệnh không được chặn Mở và Thuộc tính, nên hai lệnh này có tiến trình phụ riêng *(đề xuất)*.
- Mục ở nhiều thư mục: cắt, chép, xóa được; "Ứng dụng khác" và "Menu Windows đầy đủ…" ghi lý do từ chối.

## Không làm
Tùy biến mục trong menu, menu cho cột trái, gõ chữ cái để nhảy tới mục.
