# Kết quả các cổng giai đoạn 1

Máy đo: i7-13700, 32 GB RAM, SSD NVMe, Windows 11. Bản release.

## Cổng 1: danh sách 100.000 file (25/12/2026)

| Đo | Kết quả | Mục tiêu | |
|---|---|---|---|
| Hiện dòng đầu, thư mục đã trong cache (trung vị 5 lần) | 38 ms | dưới 100 ms | đạt |
| Cuộn 8 dòng mỗi khung hình trong 5 giây, p95 một khung | 18,1 ms (trung vị 17,6) | tối đa 20 ms | đạt |
| RAM khi rảnh, private working set, 7 tiến trình | 200 MB | dưới 300 MB | đạt |

11 trên 285 khung hình có dòng xám chờ dữ liệu khi cuộn nhanh như vậy (khoảng 17.000 px/giây).

Lõi Rust riêng (`cargo test -p sfe-core --release --test perf -- --ignored`): kết quả đầu 13 ms, đọc xong 393 ms, đổi cách sắp xếp 20 ms.

Đo lại: `node scripts/gate-scroll.mjs` (đặt `CARGO_TARGET_DIR` nếu build ở nơi khác).
