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
- [x] **NAV-6** Thêm vào cột trái: Nhạc, Video, Thùng rác, This PC, Network, OneDrive, Linux (WSL) (https://github.com/nguoimegame/smart-file-explorer/pull/6, https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **NAV-7** Nhớ thư mục và tab của lần trước (hiện luôn mở ở Tải xuống) (https://github.com/nguoimegame/smart-file-explorer/pull/4)
- [x] **NAV-8** Thanh địa chỉ: gợi ý khi gõ và lịch sử (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-9** Thanh địa chỉ: menu thư mục con ở dấu `›` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-10** Thanh địa chỉ: hiểu `%APPDATA%`, `shell:` (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-11** Nút Back/Forward trên chuột (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-12** Danh sách lịch sử của nút Back (https://github.com/nguoimegame/smart-file-explorer/pull/5)
- [x] **NAV-13** Mở lối tắt (`.lnk`) tới thư mục ngay trong app (https://github.com/nguoimegame/smart-file-explorer/pull/5)

## 2. Hiển thị danh sách
- [x] **VIEW-1** ⭐ Tự cập nhật Danh sách khi app khác đổi file (hiện phải bấm F5) (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-2** ⭐ Thumbnail ảnh, video, PDF (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-3** Icon thật của file và chương trình (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-4** Kiểu xem Icons nhiều cỡ (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-5** Kiểu xem List, Tiles, Content, Compact (https://github.com/nguoimegame/smart-file-explorer/pull/9)
- [x] **VIEW-6** Nhóm theo ngày, loại... (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-7** Sắp xếp theo Loại (hiện chỉ có Tên, Ngày sửa, Dung lượng) (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-8** Chọn, kéo rộng, đổi thứ tự cột (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-9** Thêm cột: ngày tạo, tác giả, kích thước ảnh... (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-10** Nhớ kiểu xem cho từng thư mục (https://github.com/nguoimegame/smart-file-explorer/pull/10)
- [x] **VIEW-11** Tùy chọn ẩn đuôi file và hiện file hệ thống (https://github.com/nguoimegame/smart-file-explorer/pull/8)
- [x] **VIEW-12** Trạng thái OneDrive trên từng dòng (https://github.com/nguoimegame/smart-file-explorer/pull/8)

## 3. Chọn file
- [x] **SEL-1** Kéo khung chuột để chọn (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-2** Gõ chữ cái để nhảy tới file (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-3** Đảo lựa chọn (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-4** Ô đánh dấu trên từng dòng (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-5** Ctrl + mũi tên, Ctrl + Space (https://github.com/nguoimegame/smart-file-explorer/pull/11)
- [x] **SEL-6** Tổng dung lượng các mục đang chọn (https://github.com/nguoimegame/smart-file-explorer/pull/11)

## 4. Thao tác file
- [x] **OPS-1** ⭐ Thả file từ app khác vào app (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-2** ⭐ Kéo thả giữa các thư mục trong app (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-3** Kéo ra app khác: cho phép di chuyển, và thử bằng chuột thật (đã có code, chỉ sao chép, chưa ai thử) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-4** Xóa vĩnh viễn (Shift Delete) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-5** Làm lại (Ctrl Y) (https://github.com/nguoimegame/smart-file-explorer/pull/12)
- [x] **OPS-6** Đổi tên hàng loạt (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-7** Tab để sang đổi tên file kế tiếp (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-8** Menu "Mới" đầy đủ: Word, Excel, lối tắt... (hiện có thư mục và tệp văn bản) (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-9** Làm mờ mục đang cắt (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-10** Ctrl Shift C chép đường dẫn, Alt Enter mở Thuộc tính (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-11** Dán và đổi tên ở Bản đồ (https://github.com/nguoimegame/smart-file-explorer/pull/13)
- [x] **OPS-12** Dán trong kết quả tìm kiếm (https://github.com/nguoimegame/smart-file-explorer/pull/13)

## 5. Lệnh có sẵn của Windows
Nén, giải nén, chia sẻ, Open with, Send to có thể đã hiện trong "Ứng dụng khác" hoặc "Menu Windows đầy đủ".

- [x] **WIN-1** Nút riêng cho Nén và Giải nén (https://github.com/nguoimegame/smart-file-explorer/pull/14)
- [x] **WIN-2** Nút riêng cho Chia sẻ, Open with, Send to (https://github.com/nguoimegame/smart-file-explorer/pull/15)
- [x] **WIN-3** Duyệt bên trong file ZIP như thư mục (https://github.com/nguoimegame/smart-file-explorer/pull/14)
- [x] **WIN-4** Dọn và khôi phục Thùng rác (ngoài nút Hoàn tác) (https://github.com/nguoimegame/smart-file-explorer/pull/16)
- [x] **WIN-5** Menu chuột phải cho cột trái: đẩy USB, format, đổi tên ổ (https://github.com/nguoimegame/smart-file-explorer/pull/15)
- [x] **WIN-6** Lệnh của Windows và app khác khi bấm phải vào vùng trống (https://github.com/nguoimegame/smart-file-explorer/pull/15)

## 6. Tìm kiếm
- [x] **FIND-1** Tìm trong nội dung file (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-2** Tìm trên cả máy trong một lần (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-3** Lọc theo thuộc tính: tác giả, ngày chụp, thẻ (https://github.com/nguoimegame/smart-file-explorer/pull/17)
- [x] **FIND-4** Lưu câu tìm, lịch sử tìm (https://github.com/nguoimegame/smart-file-explorer/pull/17)

## 7. Xem trước và chi tiết
- [x] **PREV-1** Xem PDF (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-2** Xem Office (https://github.com/nguoimegame/smart-file-explorer/pull/18; chỉ hiện phần chữ)
- [x] **PREV-3** Xem video, âm thanh (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-4** Sửa thuộc tính, thẻ, xếp hạng (https://github.com/nguoimegame/smart-file-explorer/pull/18)
- [x] **PREV-5** Bật/tắt và kéo rộng khung chi tiết (https://github.com/nguoimegame/smart-file-explorer/pull/18)

## 8. Mạng và tích hợp hệ thống
- [x] **SYS-1** Duyệt máy trong mạng, gắn ổ mạng (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-2** FTP (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-3** Điện thoại, máy ảnh (MTP) (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-4** Hiện dung lượng ổ mạng (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-5** Đặt làm trình duyệt file mặc định, Win E (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-6** Bộ cài đặt (`bundle.active` đang là `false`) (https://github.com/nguoimegame/smart-file-explorer/pull/19; bằng zip và script `scripts/package.ps1`, `bundle.active` vẫn tắt)

## Đợt rà thứ hai (28/12/2026)

So lại trên `main` (`0425b46`) bằng cách đọc code. Chưa đối chiếu bằng tay với File Explorer đang chạy.

### File ZIP và file nén
- [ ] **WIN-7** ⭐ Sao chép, cắt, dán, kéo file từ trong ZIP ra (hiện chỉ có nút Giải nén) (chờ merge: [#24](https://github.com/nguoimegame/smart-file-explorer/pull/24); chưa hỗ trợ cắt từ trong ZIP)
- [ ] **WIN-8** Mở ZIP có mật khẩu (chờ merge: [#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [ ] **WIN-9** Giải nén RAR, 7z, TAR; ZIP nén kiểu khác Deflate (chờ merge: [#27](https://github.com/nguoimegame/smart-file-explorer/pull/27); chưa mở được RAR, 7z có mật khẩu)
- [ ] **WIN-10** Thanh tiến trình và nút Hủy khi nén, giải nén (chờ merge: [#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [ ] **WIN-11** Thả hoặc dán file vào trong ZIP (chờ merge: [#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))

### Thao tác và điều hướng
- [ ] **OPS-13** ⭐ Enter mở mọi mục đang chọn (hiện chỉ mở khi chọn đúng một) (chờ merge: [#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [ ] **OPS-14** Kéo bằng chuột phải để chọn sao chép, di chuyển hay tạo lối tắt (chờ merge: [#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))
- [ ] **NAV-14** ⭐ Menu chuột phải ở Thùng rác, Máy này, Mạng và kết quả tìm của Windows (chờ merge: [#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [ ] **NAV-15** Chọn và mở bằng bàn phím ở các trang đó (chờ merge: [#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [ ] **NAV-16** Kéo đổi chỗ tab, kéo tab ra cửa sổ mới (chờ merge: [#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [ ] **NAV-17** Kéo thư mục vào cột trái để ghim, kéo đổi thứ tự mục ghim (chờ merge: [#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [ ] **NAV-18** Phím F4 (thanh địa chỉ), F11 (toàn màn hình) (chờ merge: [#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [ ] **NAV-19** Cột trái thấy USB vừa cắm mà không cần rời cửa sổ rồi quay lại (chờ merge: [#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [ ] **NAV-20** Trang Gallery và Libraries (chờ merge: [#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))

### Hiển thị
- [ ] **VIEW-13** Ctrl + lăn chuột để đổi cỡ, kiểu xem (chờ merge: [#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [ ] **VIEW-14** Sắp theo mọi cột (hiện chỉ Tên, Ngày sửa, Ngày tạo, Loại, Dung lượng) (chờ merge: [#29](https://github.com/nguoimegame/smart-file-explorer/pull/29))

## Không làm
- Thay hộp thoại Open/Save, desktop, taskbar của Windows: đã loại trong [bản thiết kế gốc](superpowers/specs/2026-12-25-smart-file-explorer-design.md), mục 2.
