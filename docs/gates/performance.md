# Đo hiệu năng ngoài các cổng (VIEW-20)

Đo 28/12/2026, bản release, i7-13700 (24 luồng), Windows 11. Ảnh mẫu JPEG 4000 x 3000.

| Đo | Trước | Sau |
|---|---|---|
| Luồng chính bị giữ khi mở `\\máy-không-có\...` | 2.660 ms | 6 ms |
| Như trên, địa chỉ IP không trả lời | 21.033 ms (đo riêng lõi) | 12 ms |
| Lệnh `rows` trong lúc vẽ 60 ảnh | 812 ms | 3 ms |
| Vẽ 60 ảnh thu nhỏ, cỡ 256 | 1.430 ms | 637 ms |
| 28 ô Icon lớn hiện đủ ảnh, thư mục mới | 805 ms | 448 ms |
| Mở thư mục trong ZIP 20.000 mục | 98 ms | 22 ms |
| Sắp 100.000 mục theo Tác giả | 777 ms | 56 ms |

RAM ngay sau khi vẽ ảnh với 4 tiến trình vẽ: 208 MB. `gate-scroll` không đổi: dòng đầu 20 ms, p95 16,8 ms, RAM rảnh 239 MB.

Hai dòng cuối bảng đo lại bằng `cargo test -p sfe-core --release --test perf -- --ignored`.
