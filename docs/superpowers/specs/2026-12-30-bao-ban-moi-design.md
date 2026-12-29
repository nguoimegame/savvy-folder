# Báo khi có bản mới (SYS-21)

Ngày 30/12/2026. Người dùng muốn "để người lạ dám cài". Người đang dùng 0.1.0 không có cách nào biết đã có 0.1.1 sửa lỗi.

App hứa không tự gửi gì ra ngoài, nên **mặc định tắt**, người dùng bật trong Cài đặt > Hệ thống.

| Phần | Cách làm |
|---|---|
| Nguồn | `https://savvyfolder.com/latest.json`, do `scripts/build-site.mjs` ghi từ `RELEASE`. Ra bản mới vẫn chỉ sửa một chỗ |
| Hỏi | Rust gọi bằng HTTPS, chứng chỉ của Windows, không theo chuyển hướng, đọc tối đa 4 KB. Không gửi tham số; máy chủ chỉ thấy địa chỉ IP và tên `SavvyFolder`, không có số phiên bản |
| Khi nào | Lúc mở app, cách lần hỏi trước ít nhất một ngày. Mất mạng thì im lặng, lần mở sau hỏi lại |
| Báo | Một dòng dưới thanh công cụ, có nút mở savvyfolder.com. Đóng thì ngày sau mới nhắc lại |
| Nội dung lạ | Chỉ nhận số phiên bản dạng `1.2.3`. Địa chỉ mở ra là cố định, không lấy từ mạng |

Giao diện vẫn không có quyền ra mạng: chỉ lệnh Rust này đi ra, và chỉ tới một địa chỉ.

## Không làm

- Tự tải và cài bản mới: file cài chưa ký số, nên chưa có cách chắc chắn file tải về là thật.
- Hỏi GitHub API: thêm một bên thứ ba thấy địa chỉ của người dùng.
- Hỏi lại khi app mở nhiều ngày liền: lần mở sau là đủ.
