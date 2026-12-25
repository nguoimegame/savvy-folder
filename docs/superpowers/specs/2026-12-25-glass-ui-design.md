# Giao diện kính mờ, hình khối Material

Ngày 25/12/2026. Trạng thái: **đã duyệt**.

## Mục đích
Giao diện cũ phẳng, icon nhạt, dòng nào cũng gạch chân, thư mục trống chỉ có chữ. Làm cho app có chiều sâu và hấp dẫn hơn mà không chậm hay khó đọc đi.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| Kính mờ | Chiều sâu, có chỗ cho nét vector | Tốn GPU hơn |
| Material | Gọn, nhẹ, phản hồi rõ | Ít trang trí |
| **Kết hợp (người dùng chọn)** | Chất liệu kính, hình khối và phản hồi Material | Phải giữ kỷ luật để không lẫn lộn |

## Quy tắc
- **Kính** chỉ dùng cho phần khung: thanh trên, cột trái, khung chi tiết, chân trang, Cài đặt. Danh sách, kết quả tìm và Bản đồ có nền đặc để dễ đọc và cuộn nhanh.
- **Hình khối:** nút và ô nhập dạng viên thuốc, các khung cách nhau 3 px và bo góc 12 px, dòng chọn bo tròn, icon loại file nằm trong ô màu nhạt.
- **Vector:** đường cong ở nền; hình minh họa cho thư mục trống, lọc không ra và lỗi.
- **Màu** chỉ suy từ 18 màu của theme, nên theme của người dùng vẫn đúng. Không đổi định dạng theme.
- **Chuyển động** 150–250 ms, báo một thay đổi: mở Cài đặt, đổi file đang xem, đổi thư mục, rê và bấm nút. Dòng trong danh sách không có hiệu ứng khi cuộn. Windows tắt hiệu ứng thì tắt hết; tắt độ trong suốt thì dùng nền đặc.
- **Ổ đĩa** đầy từ 90% đổi sang màu cảnh báo.

## Không làm
Đổi tính năng, phím tắt, chữ sẵn có hay bố cục cột. Không thêm gói phụ thuộc, không đụng Rust.

## Ràng buộc giữ nguyên
Dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms, RAM rảnh dưới 300 MB. Chữ trên nền đạt tương phản 4,5. Dòng cao 37 px (bài đo cuộn dựa vào số này).
