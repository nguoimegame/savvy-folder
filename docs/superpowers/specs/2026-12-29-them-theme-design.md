# Thêm theme có sẵn (SYS-14)

Ngày 29/12/2026. Người dùng yêu cầu: "Thêm một số theme cho savvy folder". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế.

**Mục tiêu:** chọn được nhiều kiểu màu ngay trong Cài đặt → Giao diện, không phải tự viết file JSON.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **Nhúng thêm file JSON vào app (chọn)** | Dùng lại định dạng, bộ kiểm tra và bộ chọn đã có; luôn có sẵn | Thêm mã giữ chỗ |
| Chép file mẫu vào `%APPDATA%` khi cài | Người dùng sửa trực tiếp được | Cập nhật app không cập nhật được theme; người dùng xóa nhầm |
| Bộ chọn màu nhấn riêng | Nhiều tổ hợp | Khó giữ đủ tương phản; là tính năng khác |

## Cách làm

| Theme | Mã | Kiểu | Màu |
|---|---|---|---|
| Giấy | `savvy-paper` | Sáng | Nền kem, nhấn nâu đất |
| Biển | `savvy-sea` | Sáng | Nền xanh nhạt, nhấn xanh dương |
| Hoa đào | `savvy-blossom` | Sáng | Nền hồng nhạt, nhấn hồng đậm |
| Đêm xanh | `savvy-midnight` | Tối | Nền xanh đen, nhấn xanh da trời |
| Than | `savvy-charcoal` | Tối | Nền đen hẳn cho màn hình OLED, nhấn vàng hổ phách |
| Tím khói | `savvy-violet` | Tối | Nền tím than, nhấn tím nhạt |
| Xuân | `savvy-spring` | Sáng | Nền xanh lộc non, nhấn xanh lá |
| Hạ | `savvy-summer` | Sáng | Nền vàng nắng, nhấn đỏ cam |
| Thu | `savvy-autumn` | Tối | Nền nâu gỗ, nhấn cam lá phong |
| Đông | `savvy-winter` | Tối | Nền xám đá, nhấn xanh băng |

- Bốn mùa thêm sau, theo yêu cầu: "Thêm 4 theme theo 4 mùa xuân hạ thu đông nữa". Hai sáng, hai tối để giữ cân bằng; Thu và Đông là tối vì bản sáng sẽ gần giống Giấy và Biển.
- Tiền tố `savvy-` để không trùng theme người dùng đã viết.
- Mọi theme qua bộ kiểm tra tương phản 4,5 của app. Chữ phụ trên dòng đang chọn (`mute`/`sel`) và cảnh báo (`vid`/`panel`) cũng giữ trên 4,5 dù bộ kiểm tra không bắt buộc.
- Tên có bản tiếng Anh. Danh sách mã giữ chỗ trong schema lấy từ chính các theme nhúng.

## Hình riêng của từng theme

Người dùng yêu cầu thêm: "Mỗi theme sẽ có 1 hình vector khác nhau".

| Theme | Hình |
|---|---|
| Sáng | Đường cong |
| Tối | Gợn nước |
| Giấy | Máy bay giấy |
| Biển | Sóng và thuyền buồm |
| Hoa đào | Cành đào |
| Đêm xanh | Trăng và chòm sao |
| Than | Mạng tinh thể |
| Tím khói | Làn khói |
| Xuân | Cành liễu non và chim én |
| Hạ | Mặt trời, mây và cánh diều |
| Thu | Lá phong rơi theo gió |
| Đông | Bông tuyết và rừng thông |

- Hình SVG vẽ bằng mã trong `ui/src/decor/Backdrop.tsx`, tô bằng màu `acc`. Trước đây mọi theme chung một hình đường cong phủ cả cửa sổ, nhưng kính mờ che gần hết; hình mới nằm ở chỗ trống của dải tab, giữa nút + và nút cửa sổ. Mở nhiều tab thì hình hẹp dần rồi hết, không chạy sau tên tab.
- Thẻ chọn theme trong Cài đặt cũng hiện hình đó.
- Theme tự viết dùng đường cong. Không thêm hình vào file theme: định dạng cố ý chỉ nhận màu, để theme lạ không chèn được gì vào giao diện.

## Không làm

- Đổi cặp sáng/tối mà "Theo Windows" dùng: vẫn là Sáng và Tối, vì cần thêm cài đặt mới, chưa ai yêu cầu.
- Đổi định dạng theme: 18 màu đã đủ.
