# Màn duyệt file: cải thiện giao diện và tối ưu code

Ngày 25/12/2026. Trạng thái: **đã duyệt** ("làm theo đề xuất"). Bổ sung cho `2026-12-25-smart-file-explorer-design.md`, mục 4.

## Mục đích
Đưa màn duyệt file về đúng mockup: đi lại được giữa các thư mục, nhìn ra loại file, dùng được bằng bàn phím, không vỡ ở cửa sổ hẹp. Sửa các chỗ lãng phí và lỗi nhỏ tìm thấy khi review.

## Không làm
Tab, hai khung, chép, chuyển, đổi tên, xóa, hoàn tác, ô tìm Ctrl K, AI trong giao diện. App vẫn không tự ghi vào file người dùng.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| Chỉ chỉnh màu và icon | Nhanh | Vẫn không đi lại được giữa các thư mục |
| **Màn duyệt theo mockup, chỉ đọc (đã chọn)** | Dùng được hằng ngày để duyệt | Chưa thao tác được file |
| Làm luôn thao tác file và tab | Gần giai đoạn 2 hơn | Đụng file thật, cần thiết kế riêng |

## Giao diện
- **Thanh trên:** Quay lại, Tiến, Lên thư mục cha, đường dẫn bấm được từng cấp (Ctrl L để gõ), ô lọc theo tên (Ctrl F), hiện file ẩn, đọc lại (F5), Cài đặt.
- **Cột trái:** Tải xuống, Tài liệu, Màn hình nền, Ảnh, thư mục người dùng; các ổ đĩa kèm dung lượng trống.
- **Danh sách:** icon màu theo loại, cột Loại ghi tên dễ đọc. Mũi tên, Home, End, PageUp, PageDown, Shift để chọn dải, Ctrl A, Enter để mở, Backspace để lên cha, Esc để bỏ chọn.
- **Khung chi tiết:** icon, tên, loại, dung lượng, ngày sửa, rồi trình xem nếu có.
- **Cửa sổ hẹp:** dưới 1080 px ẩn khung chi tiết; dưới 760 px ẩn cột trái, cột ngày và cột loại.
- **An toàn:** lọc hoặc ẩn file xong thì mục không còn nhìn thấy được bỏ chọn, và không vào menu chuột phải hay kéo thả.

## Code
- Danh sách chỉ giữ tối đa 20 trang (4.000 dòng); trang tải lỗi được xin lại tối đa 3 lần.
- Danh mục hành động tính mô tả một lần lúc khởi tạo.
- Theme chỉ áp lại khi thật sự đổi.
- Gom hằng số thuộc tính file và đổi thời gian Windows về một chỗ.

## Ràng buộc giữ nguyên
Chữ giao diện tiếng Việt. Hiện dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms, RAM rảnh dưới 300 MB. Không thêm gói phụ thuộc mới.
