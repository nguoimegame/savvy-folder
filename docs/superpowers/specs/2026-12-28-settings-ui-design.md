# Màn hình Cài đặt và cài đặt menu chuột phải: bản thiết kế

Ngày 28/12/2026. Trạng thái: Claude tự quyết theo lời dặn không xin duyệt từng đợt.

## Mục đích
Bảng Cài đặt cũ là một cột hẹp dồn mọi thứ, khó tìm. Menu chuột phải dài và không bớt được lệnh không dùng.

## Làm
- Cài đặt là hộp thoại lớn ở giữa, danh mục bên trái: Giao diện, Hiển thị, Menu chuột phải, Hệ thống, AI. Cửa sổ hẹp thì danh mục nằm ngang phía trên.
- Mỗi cài đặt là một dòng: tên, một câu giải thích khi cần, công tắc ở bên phải. Đổi là áp dụng ngay.
- Theme chọn bằng thẻ có màu xem trước thay cho danh sách thả.
- Đóng bằng nút, Esc hoặc bấm ra ngoài. Con trỏ vào hộp thoại lúc mở, về chỗ cũ lúc đóng, Tab không ra ngoài.
- Trình xem lỗi và bản cài đặt hỏng nằm ở Hệ thống; mục này có dấu chấm khi có lỗi.
- **Menu chuột phải:** bật, tắt từng lệnh của menu file, thư mục (dùng chung cho Danh sách, kết quả tìm kiếm, Bản đồ) và menu vùng trống. Có nút Hiện lại tất cả.
- "Menu Windows đầy đủ…" luôn hiện, nên lệnh đã ẩn vẫn có đường tới và menu không bao giờ trống.
- Ẩn "Ứng dụng khác" thì không hỏi lệnh của app khác nữa.

## Không làm
Đổi thứ tự lệnh, thêm lệnh riêng, ẩn từng lệnh của app khác, menu của cột trái, Home và Thùng rác. Phím tắt của lệnh đã ẩn vẫn chạy.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **Hộp thoại có danh mục (đã chọn)** | Thấy hết các nhóm, đủ chỗ cho danh sách lệnh | Che phần giữa cửa sổ |
| Giữ cột hẹp, thêm mục gập | Ít sửa | Vẫn phải cuộn dài |
| Trang riêng trong tab | Rộng nhất | Phải thêm một loại trang ảo, mất chỗ đang xem |

## Kỹ thuật
Lưu danh sách lệnh **bị ẩn** trong `sfe.prefs` (`menuHidden`), nên lệnh thêm về sau mặc định hiện. Lọc ở một chỗ: `menu/commands.ts`, bỏ luôn vạch ngăn thừa.
