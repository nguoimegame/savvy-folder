# Cổng: menu chuột phải (25/12/2026)

Máy đo: cùng máy với giai đoạn 1. Bản release. Chạy: `node scripts/gate-menu.mjs`.
App đang mở sẵn một cửa sổ thì đặt `WEBVIEW2_USER_DATA_FOLDER` sang thư mục khác để bản thử chạy riêng.

| Đo | Ngưỡng | Kết quả |
|---|---|---|
| Bấm phải ngay sau khi mở app, tới lúc menu vẽ xong | 50 ms | 26 ms |
| Các lần sau (15 lần, 5 loại mục), trung vị / xấu nhất | 50 ms | 32 / 33 ms |
| "Ứng dụng khác" có lệnh, ngay sau khi mở app | không đặt | 2,2 giây, chạy ngầm |

Trước đây menu chỉ hiện khi Windows gom xong lệnh: riêng phần đó mất 81-211 ms, tới 489 ms với loại file mới gặp.

Đã thử trong app thật: WinRAR, TortoiseGit, VS Code... hiện kèm icon; tạo lối tắt từ "Ứng dụng khác" rồi danh sách tự đọc lại; Thuộc tính một file; Shift F10, mũi tên, Esc; menu ở góc cửa sổ; Bản đồ; theme tối; Menu Windows đầy đủ.

Chưa thử: Thuộc tính của nhiều mục cùng lúc, lệnh của WinRAR hay TortoiseGit chạy tới cùng, trình đọc màn hình.

## Đo lại (28/12/2026)

Bấm phải một file PDF từng mất 60-67 ms (4 lần đo đều không đạt): bấm phải cũng chọn file, nên khung xem PDF nạp đúng lúc menu đang vẽ. Đã hoãn nạp PDF 100 ms (`ui/src/details/Media.tsx`).

| Đo | Ngưỡng | Trước | Sau (4 lần) |
|---|---|---|---|
| Ngay sau khi mở app | 50 ms | 27-30 ms | 25-30 ms |
| Các lần sau, trung vị / xấu nhất | 50 ms | 32 / 67 ms | 32 / 33 ms |
