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
- [x] **NAV-6** Thêm vào cột trái: Nhạc, Video, Thùng rác, Network, OneDrive, Linux (WSL) (đã bỏ This PC) (https://github.com/nguoimegame/smart-file-explorer/pull/6, https://github.com/nguoimegame/smart-file-explorer/pull/19)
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
- [x] **SYS-3** Điện thoại, máy ảnh (MTP) (làm ở https://github.com/nguoimegame/smart-file-explorer/pull/19, đã bỏ cùng mục Máy này; làm lại ở cột trái: https://github.com/nguoimegame/savvy-folder/pull/55, chưa thử với thiết bị thật)
- [x] **SYS-4** Hiện dung lượng ổ mạng (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-5** Đặt làm trình duyệt file mặc định, Win E (https://github.com/nguoimegame/smart-file-explorer/pull/19)
- [x] **SYS-6** Bộ cài đặt (`bundle.active` đang là `false`) (https://github.com/nguoimegame/smart-file-explorer/pull/19; bằng zip và script `scripts/package.ps1`, `bundle.active` vẫn tắt)

## Đợt rà thứ hai (28/12/2026)

So lại trên `main` (`0425b46`) bằng cách đọc code. Chưa đối chiếu bằng tay với File Explorer đang chạy.

### File ZIP và file nén
- [x] **WIN-7** ⭐ Sao chép, cắt, dán, kéo file từ trong ZIP ra (hiện chỉ có nút Giải nén) ([#24](https://github.com/nguoimegame/smart-file-explorer/pull/24)) (https://github.com/nguoimegame/savvy-folder/pull/51)
- [x] **WIN-8** Mở ZIP có mật khẩu ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [x] **WIN-9** Giải nén RAR, 7z, TAR; ZIP nén kiểu khác Deflate ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27); chưa mở được RAR, 7z có mật khẩu)
- [x] **WIN-10** Thanh tiến trình và nút Hủy khi nén, giải nén ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))
- [x] **WIN-11** Thả hoặc dán file vào trong ZIP ([#27](https://github.com/nguoimegame/smart-file-explorer/pull/27))

### Thao tác và điều hướng
- [x] **OPS-13** ⭐ Enter mở mọi mục đang chọn (hiện chỉ mở khi chọn đúng một) ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **OPS-14** Kéo bằng chuột phải để chọn sao chép, di chuyển hay tạo lối tắt ([#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))
- [x] **NAV-14** ⭐ Menu chuột phải ở Thùng rác, Máy này, Mạng và kết quả tìm của Windows ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **NAV-15** Chọn và mở bằng bàn phím ở các trang đó ([#23](https://github.com/nguoimegame/smart-file-explorer/pull/23))
- [x] **NAV-16** Kéo đổi chỗ tab, kéo tab ra cửa sổ mới ([#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [x] **NAV-17** Kéo thư mục vào cột trái để ghim, kéo đổi thứ tự mục ghim ([#26](https://github.com/nguoimegame/smart-file-explorer/pull/26))
- [x] **NAV-18** Phím F4 (thanh địa chỉ), F11 (toàn màn hình) ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **NAV-19** Cột trái thấy USB vừa cắm mà không cần rời cửa sổ rồi quay lại ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **NAV-20** Trang Gallery và Libraries ([#28](https://github.com/nguoimegame/smart-file-explorer/pull/28))

### Hiển thị
- [x] **VIEW-13** Ctrl + lăn chuột để đổi cỡ, kiểu xem ([#25](https://github.com/nguoimegame/smart-file-explorer/pull/25))
- [x] **VIEW-14** Sắp theo mọi cột (hiện chỉ Tên, Ngày sửa, Ngày tạo, Loại, Dung lượng) ([#29](https://github.com/nguoimegame/smart-file-explorer/pull/29))
- [x] **VIEW-20** App không đứng khi mở ổ mạng tắt, khi vẽ nhiều ảnh thu nhỏ; mở ZIP lớn và sắp theo kích thước ảnh, tác giả nhanh hơn ([#41](https://github.com/nguoimegame/smart-file-explorer/pull/41))

## Đợt rà thứ ba (28/12/2026): so với file explorer khác

So với Files, File Pilot, OneCommander, XYplorer, Directory Opus, Total Commander và File Explorer bản 2026. Phần của app chỉ đọc code trên `main` (`91d1057`), chưa chạy app. Phần của app khác lấy từ trang giới thiệu của họ. Thứ tự các đợt là *(đề xuất)*.

### Đợt 1: nên làm trước
- [x] **NAV-21** ⭐ Hai khung cạnh nhau, có lệnh chép/chuyển sang khung kia (Files, OneCommander, XYplorer, Opus; màn 4 của [bản thiết kế gốc](superpowers/specs/2026-12-25-smart-file-explorer-design.md)) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **PREV-6** ⭐ Xem nhanh bằng phím Space (OneCommander) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **VIEW-15** ⭐ Dung lượng thư mục ngay trong danh sách, kèm vạch so sánh (Files, XYplorer; có trong thiết kế gốc) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **NAV-22** ⭐ Bảng lệnh: gõ tên để chạy lệnh (Files, File Pilot; Ctrl K hiện là tìm trong thư mục con nên phải chọn phím) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **OPS-15** ⭐ Đổi tên hàng loạt nâng cao: tìm/thay, regex, số thứ tự, ngày, xem trước (XYplorer, OneCommander, Total Commander; hiện chỉ ra `tên (1)`, `tên (2)`) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **NAV-23** ⭐ Mở lại tab vừa đóng, Ctrl Shift T (Files) (https://github.com/nguoimegame/smart-file-explorer/pull/32)
- [x] **WIN-12** ⭐ Nút riêng cho Mở Terminal tại đây (có thể đã hiện trong menu Windows) (https://github.com/nguoimegame/smart-file-explorer/pull/32)

### Đợt 2: tính năng thông minh trong thiết kế gốc
- [x] **FIND-5** Tìm bằng câu thường, hiện từng điều kiện app đã hiểu và bỏ được (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **FIND-6** Tìm theo nghĩa, model chạy trên máy (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **FIND-7** Tìm chữ trong ảnh bằng OCR của Windows (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **OPS-16** Đề xuất dọn dẹp: duyệt từng dòng, chỉ đổi khi bấm Áp dụng (https://github.com/nguoimegame/smart-file-explorer/pull/33)
- [x] **PREV-7** Tóm tắt nội dung file và gợi ý file liên quan, chạy trên máy (https://github.com/nguoimegame/smart-file-explorer/pull/33)

### Đợt 3: dọn dẹp và quản lý
- [x] **FIND-8** Tìm file trùng (XYplorer, Opus, Total Commander) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-17** So sánh và đồng bộ hai thư mục (Opus, Total Commander; làm sau NAV-21) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **VIEW-16** Nhãn màu và lọc theo nhãn (Files, XYplorer, Opus; hiện chỉ sửa được thẻ chữ) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **VIEW-17** Xem phẳng: gộp file của mọi thư mục con vào một danh sách (XYplorer, File Pilot) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-18** Giá tạm: gom file từ nhiều nơi rồi chép một lần (Paper Folders của XYplorer) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **OPS-19** Báo app nào đang giữ file khi không xóa, di chuyển được (File Explorer bản 2026) (https://github.com/nguoimegame/smart-file-explorer/pull/34)
- [x] **PREV-8** Mã băm MD5, SHA-256 (Files; XYplorer có kiểm tra mã băm) (https://github.com/nguoimegame/smart-file-explorer/pull/34)

### Đợt 4: cho người dùng nâng cao
- [x] **SYS-7** Tự đổi phím tắt (Files, File Pilot, XYplorer, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **SYS-8** Lệnh và script tự đặt (OneCommander, XYplorer, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **OPS-20** Hàng đợi sao chép (XYplorer, Opus); tiến độ ở thanh trạng thái, có Tạm dừng (thiết kế gốc) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **VIEW-18** Trạng thái Git: file đã đổi, nhánh đang mở (Files) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **OPS-21** Đổi định dạng và cỡ ảnh hàng loạt (OneCommander, Opus) (https://github.com/nguoimegame/smart-file-explorer/pull/35)
- [x] **VIEW-19** Kiểu xem cột lồng nhau như Finder (OneCommander) (https://github.com/nguoimegame/smart-file-explorer/pull/35)

### Chưa nên làm *(đề xuất)*
- [x] **SYS-9** SFTP và ổ đám mây riêng: tốn công, OneDrive đã có (https://github.com/nguoimegame/savvy-folder/pull/56)
- [x] **SYS-10** Hệ thống plugin lớn hơn: đã có extension xem file và MCP (https://github.com/nguoimegame/savvy-folder/pull/57)

## Trước khi mở mã nguồn
- [x] **SYS-11** Đổi tên app thành SavvyFolder (https://github.com/nguoimegame/savvy-folder/pull/46)

## Yêu cầu thêm
- [x] **WIN-13** Giải phóng dung lượng ổ đĩa như Disk Cleanup của Windows (https://github.com/nguoimegame/savvy-folder/pull/48)
- [x] **SYS-12** Trang giới thiệu trên GitHub Pages (https://github.com/nguoimegame/savvy-folder/pull/50)
- [x] **OPS-22** Chép file lên FTP từ trong app (https://github.com/nguoimegame/savvy-folder/pull/52)
- [x] **WIN-14** Giải nén RAR, 7z có mật khẩu (https://github.com/nguoimegame/savvy-folder/pull/53)
- [x] **VIEW-21** Nhãn màu theo file khi đổi tên ngoài app (https://github.com/nguoimegame/savvy-folder/pull/54)
- [x] **SYS-13** Giao diện tiếng Anh (https://github.com/nguoimegame/savvy-folder/pull/58)
- [x] **SYS-14** Thêm 10 theme có sẵn, trong đó có bốn mùa; mỗi theme có hình vector riêng (https://github.com/nguoimegame/savvy-folder/pull/60)
- [x] **SYS-16** File cài `.exe` bấm đúp, gỡ được từ Cài đặt của Windows ([thiết kế](superpowers/specs/2026-12-29-trinh-cai-exe-design.md)) ([PR 81](https://github.com/nguoimegame/savvy-folder/pull/81))
- [x] **SYS-15** Giao diện theo mọi ngôn ngữ của Windows 11 ([thiết kế](superpowers/specs/2026-12-29-da-ngon-ngu-design.md)) ([PR 79](https://github.com/nguoimegame/savvy-folder/pull/79))
- [x] **SYS-17** Trang giới thiệu: nút tải file cài, thử 12 theme ngay trên trang ([thiết kế](superpowers/specs/2026-12-29-trang-gioi-thieu-theme-design.md)) ([PR 83](https://github.com/nguoimegame/savvy-folder/pull/83))
- [x] **SYS-18** Trang giới thiệu bằng 12 ngôn ngữ ([thiết kế](superpowers/specs/2026-12-29-trang-gioi-thieu-da-ngon-ngu-design.md)) ([PR 84](https://github.com/nguoimegame/savvy-folder/pull/84))
- [x] **SYS-19** Mở mã nguồn: README tiếng Anh, hướng dẫn đóng góp, báo bảo mật, mẫu issue và PR, giấy phép thư viện chép sẵn ([PR 86](https://github.com/nguoimegame/savvy-folder/pull/86))
- [x] **SYS-20** Trình cài báo khi máy thiếu WebView2 và mở link tải của Microsoft ([thiết kế](superpowers/specs/2026-12-29-trinh-cai-exe-design.md)) ([PR 100](https://github.com/nguoimegame/savvy-folder/pull/100))
- [ ] **SYS-21** Báo khi có bản mới, mặc định tắt ([thiết kế](superpowers/specs/2026-12-30-bao-ban-moi-design.md)) ([PR 101](https://github.com/nguoimegame/savvy-folder/pull/101))
- [ ] **SYS-22** File cài build trên GitHub kèm chứng nhận nguồn gốc; sẵn sàng cho winget và ký số ([cách làm](releasing.md)) ([PR 102](https://github.com/nguoimegame/savvy-folder/pull/102))
- [x] **PREV-9** Trình xem mã nguồn: tô màu cú pháp, số dòng (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-10** Trình xem Markdown có định dạng (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-11** Trình xem CSV dạng bảng, sắp xếp theo cột (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-12** Trình xem font, báo chữ tiếng Việt còn thiếu (https://github.com/nguoimegame/savvy-folder/pull/62)
- [x] **PREV-13** Trình xem JSON dạng cây ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-14** Trình xem ảnh HEIC, TIFF, Photoshop ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-15** Trình xem ebook EPUB ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-16** Trình xem mô hình 3D: STL, OBJ, GLB ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-17** Trình xem cơ sở dữ liệu SQLite ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))
- [x] **PREV-18** Trình xem email EML ([PR 64](https://github.com/nguoimegame/savvy-folder/pull/64))

## Tính năng thông minh, đợt hai
[Thiết kế](superpowers/specs/2026-12-29-tu-sap-xep-design.md)

- [x] **FIND-9** Chỉ mục nền cho tìm chữ trong ảnh và tìm theo nghĩa ([PR 66](https://github.com/nguoimegame/savvy-folder/pull/66))
- [x] **OPS-23** Luật tự sắp xếp thư mục ([PR 67](https://github.com/nguoimegame/savvy-folder/pull/67))
- [x] **OPS-24** Gợi ý tên theo nội dung ([PR 68](https://github.com/nguoimegame/savvy-folder/pull/68))
- [x] **VIEW-22** Thư mục nào vừa phình ra ([PR 69](https://github.com/nguoimegame/savvy-folder/pull/69))
- [x] **FIND-10** Tìm ảnh gần giống ([PR 70](https://github.com/nguoimegame/savvy-folder/pull/70))
- [x] **OPS-25** Gợi ý nơi chuyển đến ([PR 71](https://github.com/nguoimegame/savvy-folder/pull/71))
- [x] **FIND-11** Nhận ra các phiên bản của một tài liệu ([PR 72](https://github.com/nguoimegame/savvy-folder/pull/72))
- [x] **PREV-19** File này tải từ đâu ([PR 73](https://github.com/nguoimegame/savvy-folder/pull/73))

## Tính năng thông minh, đợt ba
[Thiết kế](superpowers/specs/2026-12-29-thoi-quen-va-tong-ket-design.md)

- [x] **OPS-26** Gợi ý luật từ thói quen chuyển file ([PR #75](https://github.com/nguoimegame/savvy-folder/pull/75))
- [x] **OPS-27** Tổng kết thư mục: bộ cài, file trùng, bản cũ, file lâu không dùng ([PR #76](https://github.com/nguoimegame/savvy-folder/pull/76))

## Không làm
- Thay hộp thoại Open/Save, desktop, taskbar của Windows: đã loại trong [bản thiết kế gốc](superpowers/specs/2026-12-25-smart-file-explorer-design.md), mục 2.
