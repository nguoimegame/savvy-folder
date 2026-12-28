# Theo dõi tính năng còn thiếu so với File Explorer

Lập ngày 28/12/2026, bằng cách đọc code nhánh `main` (`9ff3bb2`) và so với File Explorer của Windows 11. Chưa chạy app để thử từng mục.

**Cách dùng**
- `[ ]` chưa làm, `[x]` đã xong và đã vào `main`.
- Đang làm thì giữ `[ ]` và ghi thêm cuối dòng: `(đang làm: tên nhánh)`. Xong thì ghi link PR.
- Quyết định không làm thì chuyển xuống mục "Không làm", kèm lý do.
- ⭐ là mục nên làm trước *(đề xuất)*.
- Mã (`NAV-1`...) không đổi và không dùng lại, để nhắc tới trong spec, commit, PR.

## Thứ tự làm *(đề xuất)*

| Đợt | Nội dung | Mã |
|---|---|---|
| 1 | Tự làm mới, kéo thả | VIEW-1, OPS-1, OPS-2, OPS-3 |
| 2 | Tab, ghim thư mục | NAV-1, NAV-2, NAV-3 |
| 3 | Thumbnail, kiểu xem Icons | VIEW-2, VIEW-4 |
| 4 | Chọn file nhanh, xóa vĩnh viễn, đổi tên hàng loạt | SEL-1, SEL-2, OPS-4, OPS-6 |

## 1. Cửa sổ và điều hướng
- [x] **NAV-1** ⭐ Tab (Ctrl T, Ctrl W) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-2** Mở thư mục trong tab mới hoặc cửa sổ mới (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-3** ⭐ Ghim thư mục vào cột trái (Quick access) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-4** Trang Home: file gần đây, yêu thích (https://github.com/nguoimegame/smart-file-explorer/pull/6)
- [x] **NAV-5** Cây thư mục mở rộng được ở cột trái (https://github.com/nguoimegame/smart-file-explorer/pull/6)
- [ ] **NAV-6** Thêm vào cột trái: Nhạc, Video, Thùng rác, This PC, Network, OneDrive, Linux (WSL) (một phần đã vào main: Nhạc, Video, OneDrive, WSL, https://github.com/nguoimegame/smart-file-explorer/pull/6; còn Thùng rác, This PC, Network) (phần còn lại đang làm: feat/system)
- [x] **NAV-7** Nhớ thư mục và tab của lần trước (hiện luôn mở ở Tải xuống) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-8** Thanh địa chỉ: gợi ý khi gõ và lịch sử (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-9** Thanh địa chỉ: menu thư mục con ở dấu `›` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-10** Thanh địa chỉ: hiểu `%APPDATA%`, `shell:` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-11** Nút Back/Forward trên chuột (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-12** Danh sách lịch sử của nút Back (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-13** Mở lối tắt (`.lnk`) tới thư mục ngay trong app (https://github.com/nguoimegame/smart-file-explorer/pull/5)

## 2. Hiển thị danh sách
- [ ] **VIEW-1** ⭐ Tự cập nhật Danh sách khi app khác đổi file (hiện phải bấm F5) (đang làm: feat/list-data)
- [ ] **VIEW-2** ⭐ Thumbnail ảnh, video, PDF (đang làm: feat/thumbs-views)
- [ ] **VIEW-3** Icon thật của file và chương trình (đang làm: feat/thumbs-views)
- [ ] **VIEW-4** Kiểu xem Icons nhiều cỡ (đang làm: feat/thumbs-views)
- [ ] **VIEW-5** Kiểu xem List, Tiles, Content, Compact (đang làm: feat/thumbs-views)
- [ ] **VIEW-6** Nhóm theo ngày, loại... (đang làm: feat/group-columns)
- [ ] **VIEW-7** Sắp xếp theo Loại (hiện chỉ có Tên, Ngày sửa, Dung lượng) (đang làm: feat/list-data)
- [ ] **VIEW-8** Chọn, kéo rộng, đổi thứ tự cột (đang làm: feat/group-columns)
- [ ] **VIEW-9** Thêm cột: ngày tạo, tác giả, kích thước ảnh... (đang làm: feat/group-columns)
- [ ] **VIEW-10** Nhớ kiểu xem cho từng thư mục (đang làm: feat/group-columns)
- [ ] **VIEW-11** Tùy chọn ẩn đuôi file và hiện file hệ thống (đang làm: feat/list-data)
- [ ] **VIEW-12** Trạng thái OneDrive trên từng dòng (đang làm: feat/list-data)

## 3. Chọn file
- [ ] **SEL-1** Kéo khung chuột để chọn (đang làm: feat/selection)
- [ ] **SEL-2** Gõ chữ cái để nhảy tới file (đang làm: feat/selection)
- [ ] **SEL-3** Đảo lựa chọn (đang làm: feat/selection)
- [ ] **SEL-4** Ô đánh dấu trên từng dòng (đang làm: feat/selection)
- [ ] **SEL-5** Ctrl + mũi tên, Ctrl + Space (đang làm: feat/selection)
- [ ] **SEL-6** Tổng dung lượng các mục đang chọn (đang làm: feat/selection)

## 4. Thao tác file
- [ ] **OPS-1** ⭐ Thả file từ app khác vào app (đang làm: feat/file-ops)
- [ ] **OPS-2** ⭐ Kéo thả giữa các thư mục trong app (đang làm: feat/file-ops)
- [ ] **OPS-3** Kéo ra app khác: cho phép di chuyển, và thử bằng chuột thật (đã có code, chỉ sao chép, chưa ai thử) (đang làm: feat/file-ops)
- [ ] **OPS-4** Xóa vĩnh viễn (Shift Delete) (đang làm: feat/file-ops)
- [ ] **OPS-5** Làm lại (Ctrl Y) (đang làm: feat/file-ops)
- [ ] **OPS-6** Đổi tên hàng loạt (đang làm: feat/file-ops-2)
- [ ] **OPS-7** Tab để sang đổi tên file kế tiếp (đang làm: feat/file-ops-2)
- [ ] **OPS-8** Menu "Mới" đầy đủ: Word, Excel, lối tắt... (hiện có thư mục và tệp văn bản) (đang làm: feat/file-ops-2)
- [ ] **OPS-9** Làm mờ mục đang cắt (đang làm: feat/file-ops-2)
- [ ] **OPS-10** Ctrl Shift C chép đường dẫn, Alt Enter mở Thuộc tính (đang làm: feat/file-ops-2)
- [ ] **OPS-11** Dán và đổi tên ở Bản đồ (đang làm: feat/file-ops-2)
- [ ] **OPS-12** Dán trong kết quả tìm kiếm (đang làm: feat/file-ops-2)

## 5. Lệnh có sẵn của Windows
Nén, giải nén, chia sẻ, Open with, Send to có thể đã hiện trong "Ứng dụng khác" hoặc "Menu Windows đầy đủ".

- [ ] **WIN-1** Nút riêng cho Nén và Giải nén (đang làm: feat/windows-integration)
- [ ] **WIN-2** Nút riêng cho Chia sẻ, Open with, Send to (đang làm: feat/windows-integration-2)
- [ ] **WIN-3** Duyệt bên trong file ZIP như thư mục (đang làm: feat/windows-integration)
- [ ] **WIN-4** Dọn và khôi phục Thùng rác (ngoài nút Hoàn tác) (đang làm: feat/recycle-bin)
- [ ] **WIN-5** Menu chuột phải cho cột trái: đẩy USB, format, đổi tên ổ (đang làm: feat/windows-integration-2)
- [ ] **WIN-6** Lệnh của Windows và app khác khi bấm phải vào vùng trống (đang làm: feat/windows-integration-2)

## 6. Tìm kiếm
- [ ] **FIND-1** Tìm trong nội dung file (đang làm: feat/search-filters)
- [ ] **FIND-2** Tìm trên cả máy trong một lần (đang làm: feat/search-filters)
- [ ] **FIND-3** Lọc theo thuộc tính: tác giả, ngày chụp, thẻ (đang làm: feat/search-filters)
- [ ] **FIND-4** Lưu câu tìm, lịch sử tìm (đang làm: feat/search-filters)

## 7. Xem trước và chi tiết
- [ ] **PREV-1** Xem PDF (đang làm: feat/preview)
- [ ] **PREV-2** Xem Office (đang làm: feat/preview)
- [ ] **PREV-3** Xem video, âm thanh (đang làm: feat/preview)
- [ ] **PREV-4** Sửa thuộc tính, thẻ, xếp hạng (đang làm: feat/preview)
- [ ] **PREV-5** Bật/tắt và kéo rộng khung chi tiết (đang làm: feat/preview)

## 8. Mạng và tích hợp hệ thống
- [ ] **SYS-1** Duyệt máy trong mạng, gắn ổ mạng (đang làm: feat/system)
- [ ] **SYS-2** FTP (đang làm: feat/system)
- [ ] **SYS-3** Điện thoại, máy ảnh (MTP) (đang làm: feat/system)
- [ ] **SYS-4** Hiện dung lượng ổ mạng (đang làm: feat/system)
- [ ] **SYS-5** Đặt làm trình duyệt file mặc định, Win E (đang làm: feat/system)
- [ ] **SYS-6** Bộ cài đặt (`bundle.active` đang là `false`) (đang làm: feat/system)

## Không làm
- Thay hộp thoại Open/Save, desktop, taskbar của Windows: đã loại trong [bản thiết kế gốc](superpowers/specs/2026-12-25-smart-file-explorer-design.md), mục 2.
