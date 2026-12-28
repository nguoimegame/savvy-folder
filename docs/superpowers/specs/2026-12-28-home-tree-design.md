# Trang Home, cây thư mục, thêm chỗ ở cột trái (đợt 1C: NAV-4, 5, 6)

## Ý định
Có một chỗ bắt đầu để tới lại thứ hay dùng, đi sâu vào thư mục ngay từ cột trái, và thấy những chỗ File Explorer vẫn có. Đã duyệt ngày 2026-12-28.

## Hành vi
- **Home**: mục đầu cột trái (đường dẫn nội bộ `sfe:home`). Ba khối: Thường dùng (thư mục chuẩn và đã ghim), Yêu thích, Gần đây (30 file từ thư mục Recent của Windows, chỉ file còn tồn tại trên ổ đĩa). Bấm đúp hoặc Enter để mở. Chuột phải: Mở, Mở thư mục chứa, thêm hoặc bỏ Yêu thích.
- **Yêu thích**: thêm bằng chuột phải vào file ("Thêm vào Yêu thích"), lưu trong `settings.json`.
- Ở Home không có lọc, tìm, Bản đồ hay lệnh file. App vẫn mở ở các tab lần trước.
- **Cây thư mục**: mũi tên cạnh ổ đĩa, thư mục chuẩn, thư mục ghim; mở ra thì đọc thư mục con (theo "Hiện file ẩn"). Cây không tự bung theo thư mục đang xem.
- **Chỗ mới**: Nhạc, Video, OneDrive (khi có), Linux (các bản WSL, trừ `docker-desktop*`).

## Cách làm
Cây: mũi tên ngay trên mục sẵn có (đã chọn), thay vì một bảng cây riêng gốc "This PC" (tốn chỗ, trùng cột trái). Home là một "đường dẫn" đặc biệt để tab, lịch sử, Quay lại chạy như thường.

## Ngoài phạm vi
Thùng rác (đợt 5), This PC và Network (đợt 8); NAV-6 mới xong một phần.
