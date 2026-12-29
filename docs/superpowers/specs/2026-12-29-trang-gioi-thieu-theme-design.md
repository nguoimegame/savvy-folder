# Trang giới thiệu: tải về trước, thử theme ngay trên trang (SYS-17)

Ngày 29/12/2026. Trang ở `site/` (SYS-12) viết trước khi có file cài `.exe` (SYS-16) và 12 theme (SYS-14), nên vẫn bảo người xem tự build và chưa nhắc tới theme.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **Giữ nhận diện, sửa chỗ yếu (chọn)** | Trang vẫn khớp với app; đổi ít | Không có diện mạo mới hẳn |
| Thiết kế lại từ đầu | Khác biệt hơn | Bỏ phần đang tốt, dễ lệch với app |

## Cách làm

| Phần | Cách làm |
|---|---|
| Đầu trang | Tiêu đề hai dòng, nút chính tải thẳng `SavvyFolder-0.1.0-setup.exe` |
| Ô tìm thử | Thêm dải tab có hình của theme và biểu tượng theo loại file |
| Theme | 12 ô thu nhỏ, bấm là đổi màu cả trang. Màu và hình chép vào `site/themes.js`; màu nền đậm của trang suy ra từ màu nhấn |
| So sánh | Hai thanh của một việc nằm chồng nhau, thêm cột kết quả lấy từ README |
| Cài đặt | File cài, cảnh báo SmartScreen và SHA-256 ở trên; tự build nằm trong phần mở ra |
| Địa chỉ | `canonical` và thẻ chia sẻ dùng `https://savvyfolder.com/`, vì địa chỉ github.io đã chuyển hướng sang đó |

Tắt script thì phần theme ẩn đi, còn lại vẫn đọc được. Máy bật giảm chuyển động thì đổi màu ngay, không loang.

## Không làm

- Nhớ theme đã chọn: đây là chỗ xem thử, tải lại thì về màu theo máy.
- Tự tìm bản phát hành mới nhất: phải gọi API của GitHub từ trang. Ra bản mới thì sửa phiên bản, dung lượng và SHA-256 trong `scripts/build-site.mjs`.
- Tải font: trang không lấy gì từ máy chủ khác.
