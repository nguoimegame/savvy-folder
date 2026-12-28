# Đợt 4: cho người dùng nâng cao

Ngày 28/12/2026. Người dùng bảo làm hết, không hỏi lại: mọi lựa chọn dưới đây là do Claude chọn.

| Mã | Cách làm |
|---|---|
| SYS-7 | Cài đặt, mục Phím tắt: đặt phím khác cho các lệnh chung. Phím cũ của lệnh đã đổi thì không còn tác dụng. |
| SYS-8 | Lệnh tự đặt: tên, chương trình, tham số có `{path}`, `{paths}`, `{dir}`. Chạy thẳng chương trình, không qua shell, nên tên file không chèn được lệnh. Gọi từ bảng lệnh. |
| OPS-20 | "Dán vào hàng đợi": chép lần lượt, tiến độ, Tạm dừng và Hủy ở thanh trạng thái; không bao giờ ghi đè (trùng tên thì đặt tên mới); Ctrl Z được. Dán thường vẫn dùng hộp thoại của Windows. |
| VIEW-18 | Bật trong Kiểu xem, mặc định tắt: chạy `git status` (tắt fsmonitor và hook) và chấm trạng thái từng mục, hiện tên nhánh. Tắt sẵn vì kho lạ có thể khai lệnh trong cấu hình của nó. |
| OPS-21 | Đổi định dạng (JPG, PNG, BMP) và thu nhỏ theo cạnh dài, bằng bộ giải mã ảnh của Windows trong tiến trình phụ; ra file mới, không đè ảnh gốc. |
| VIEW-19 | Kiểu "Cột lồng nhau": cột thư mục cha bên trái, thư mục đang xem ở giữa (đủ mọi thao tác), nội dung thư mục đang chọn bên phải. |

Không làm: SYS-9 (SFTP, ổ đám mây riêng) và SYS-10 (plugin lớn hơn), đã ghi là "chưa nên làm".
