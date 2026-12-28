# Thanh địa chỉ, lịch sử, lối tắt (đợt 1B: NAV-8 đến NAV-13)

## Ý định
Đi tới một chỗ bằng thanh địa chỉ và chuột nhanh như File Explorer, và không bị văng khỏi app khi bấm đúp lối tắt thư mục. Đã duyệt ngày 2026-12-28.

## Hành vi
- Gợi ý khi gõ: tối đa 10 thư mục con khớp đầu tên; `↑` `↓` chọn, `Tab` điền (thêm `\`), `Enter` đi. Thư mục ẩn chỉ hiện khi đang bật "Hiện file ẩn" hoặc chữ gõ bắt đầu bằng `.`.
- Lịch sử địa chỉ: ô vừa mở (chưa gõ gì) thì hiện 20 địa chỉ đã gõ gần nhất; nhớ sau khi tắt app. Địa chỉ không tồn tại thì không nhớ.
- Dấu `›`: bấm thì xổ thư mục con của cấp bên trái; cấp đang đi qua được đánh dấu.
- `%BIẾN%` và `shell:tên` được đổi ra đường dẫn thật. Biến lạ giữ nguyên. Chỗ ảo (`shell:RecycleBinFolder`) báo "chưa xem được trong app".
- Nút chuột 4, 5: Quay lại, Tiến tới.
- Chuột phải vào Quay lại / Tiến tới: tối đa 15 chỗ, chọn để nhảy thẳng.
- Lối tắt tới thư mục mở trong app; lối tắt khác mở như cũ.

## Ngoài phạm vi
Bấm giữa vào lối tắt, lối tắt trên Bản đồ, gợi ý đường dẫn mạng chưa gõ tới tên chia sẻ.

## Cách làm
Một cách hợp lý: backend lo phần cần Windows (đổi địa chỉ, liệt kê thư mục con, đọc đích lối tắt), UI dùng lại `Menu` sẵn có; lịch sử địa chỉ cất ở `localStorage` như tab. Đọc lối tắt chỉ lấy đường dẫn đã ghi, không gọi `Resolve` (tránh hộp thoại và chờ tìm kiếm).
