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

## Chạy lại các cổng sau VIEW-20 (29/12/2026)

Cùng máy, bản release của `main` (`5aa073f`), chạy lần lượt.

| Cổng | Đo | Ngưỡng | Kết quả |
|---|---|---|---|
| `gate-menu` | Ngay sau khi mở app | 50 ms | 31 ms |
| `gate-menu` | Các lần sau, trung vị / xấu nhất | 50 ms | 32 / 33 ms |
| `gate-search` | Kết quả đầu, thư mục 100.000 file | 300 ms | 127 ms |
| `gate-search` | RAM rảnh 5 phút sau khi rời tìm kiếm | 300 MB | 176 MB |
| `gate-space` | Ô đầu, thư mục 100.000 file | 500 ms | 95 ms |
| `gate-space` | RAM rảnh 5 phút sau khi rời Bản đồ | 300 MB | 161 MB |

## So với File Explorer (29/12/2026)

`node scripts/bench-explorer.mjs`, 7 lần. Cách đo và cách đọc số: [README](../../README.md#compared-with-file-explorer).

| Việc | App này | File Explorer | Kết quả |
|---|---|---|---|
| Mở cửa sổ mới, thư mục 5.000 file | **609 ms** (556–623) | 673 ms (638–694) | App nhanh hơn chút ít |
| Mở thư mục 5.000 file | 227 ms (208–258) | **187 ms** (158–271) | File Explorer nhanh hơn chút ít |
| Mở thư mục 100.000 file | **242 ms** (224–284) | 923 ms (774–1.016) | App nhanh gấp 3,8 lần |
| Đảo thứ tự tên, 100.000 file | **119 ms** (99–124) | 466 ms (409–485) | App nhanh gấp 3,9 lần |
| Tìm 1 file trong 100.000 file, chưa lập chỉ mục | **98 ms** (91–128) | 2.704 ms (2.096–2.727) | App nhanh gấp 27 lần |
| Mở ZIP 20.000 mục, lần đầu | **266 ms** (184–291) | 1.703 ms (1.350–1.851) | App nhanh gấp 6,4 lần |
| Mở lại ZIP đó | 264 ms (198–292) | **184 ms** (168–205) | File Explorer nhanh hơn |
| RAM khi đang mở 100.000 file (đo 1 lần) | 194 MB, 10 tiến trình | **162 MB**, 1 tiến trình | File Explorer nhẹ hơn |
