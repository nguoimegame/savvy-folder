# Thao tác file: bản thiết kế

Ngày 25/12/2026. Trạng thái: **đã duyệt**. Bổ sung cho `2026-12-25-smart-file-explorer-design.md`, `2026-12-25-folder-search-design.md` và `2026-12-25-space-map-design.md`. Làm trên nhánh tách từ `main`.

**Bạn đã chọn:** dùng hộp thoại tiến độ và trùng tên của Windows; app tự gọi `IFileOperation` trong tiến trình phụ riêng và tự ghi nhật ký để hoàn tác (hướng 1). Mục ghi *(đề xuất)* là do Claude chọn.

## Mục đích
Đổi tên, tạo mới, chép, cắt, dán, xóa và hoàn tác ngay trong app, để việc hằng ngày không phải quay về File Explorer *(đề xuất, suy từ yêu cầu)*.

## Không làm
- Kéo thả vào app hoặc giữa các thư mục, tab, tự làm mới khi app khác đổi thư mục.
- Tiến độ vẽ trong app và nút Tạm dừng ở thanh trạng thái (hoãn; hộp thoại Windows lo phần này).
- Xóa vĩnh viễn theo ý người dùng (`Shift Delete` không làm gì).
- Làm lại (Ctrl Y), giữ nhật ký sau khi đóng app, làm mờ mục đang cắt.
- Mẫu "Mới" của Windows (Word, Excel...), dán ảnh hay chữ thành file, đổi tên hàng loạt.
- AI được sửa file: MCP vẫn chỉ đọc.

**Coi là thất bại nếu**
- Một lệnh chạy vào file khác với file đang chọn.
- File bị mất vĩnh viễn mà Windows không hỏi trước.
- Hoàn tác đụng vào file không phải do thao tác đó tạo ra hay di chuyển, hoặc làm được một phần mà không báo.
- Bấm Ctrl C, Ctrl V hay Delete trong một ô nhập lại tác động lên file.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **`IFileOperation` trong tiến trình phụ, nhật ký riêng (đã chọn)** | Hộp thoại Windows, Thùng rác, hoàn tác được; không khóa menu chuột phải | Phải tự viết nhật ký và hoàn tác |
| Gọi lại lệnh Copy, Paste, Delete của menu Windows | Ít code | Không biết file nào đã đổi nên không hoàn tác được; chép lâu có thể khóa menu |
| Gọi `IFileOperation` ngay trong tiến trình chính | Đỡ một tiến trình | Extension lỗi hoặc ổ treo làm sập cả app |

Nhật ký: bản thiết kế gốc ghi SQLite. Đợt này giữ trong bộ nhớ, chưa thêm gói phụ thuộc *(đề xuất)*.

## Giao diện
```
[←][→][↑]  D: › Tai lieu                     [Lọc theo tên] ...
[Mới ▾] | Cắt  Chép  Dán  Đổi tên  Xóa
  Tên                 Sửa lần cuối   Loại   Dung lượng
...
12 mục · đã chọn 2 · Đã xóa 2 mục  [Hoàn tác]
```

**Thanh lệnh** có chữ, nằm dưới thanh địa chỉ. Lệnh không dùng được thì mờ đi *(đề xuất)*.

| Lệnh | Phím | Ghi chú |
|---|---|---|
| Thư mục mới | Ctrl Shift N | Tên mặc định "Thư mục mới", vào đổi tên ngay |
| Tệp văn bản mới | | Tên mặc định "Tệp mới.txt", vào đổi tên ngay |
| Cắt, Chép, Dán | Ctrl X, Ctrl C, Ctrl V | Dùng chung clipboard với File Explorer, cả hai chiều |
| Đổi tên | F2 | Sửa tại chỗ, bôi sẵn phần tên trước đuôi. Enter hoặc bấm ra ngoài là lưu, Esc là bỏ. Chỉ một mục |
| Xóa | Delete | Vào Thùng rác |
| Hoàn tác | Ctrl Z | Một lần bấm hoàn tác một lệnh, mới nhất trước |

- **Bấm phải vùng trống** trong danh sách: menu nhỏ của app gồm Dán, Thư mục mới, Tệp văn bản mới *(đề xuất)*.
- **Đang gõ** trong ô nhập, khi Cài đặt đang mở, hoặc con trỏ ở khung chi tiết: các phím trên giữ nghĩa chữ thường, không đụng file.
- **Sau mỗi lệnh:** danh sách đọc lại, giữ vị trí cuộn, chọn sẵn mục vừa tạo, dán hoặc đổi tên. Thanh trạng thái ghi việc vừa làm kèm nút Hoàn tác.
- **Đổi tên lỗi** (tên trống, ký tự cấm, trùng tên, file đang mở): giữ tên cũ, ghi lý do. Đổi đuôi file không hỏi lại *(đề xuất)*.

### Menu chuột phải của Windows
Lệnh Delete, Paste, Rename chọn từ menu này được app nhận lại và chạy theo đường của app, để hoàn tác được *(đề xuất)*. Cut và Copy để Windows chạy như hiện nay. Lệnh của app khác (WinRAR, TortoiseGit...) không ghi nhật ký.

### Theo từng kiểu xem
| Lệnh | Danh sách | Kết quả tìm | Bản đồ |
|---|---|---|---|
| Xóa, Cắt, Chép | Có | Có, kể cả nhiều thư mục | Có (một ô) |
| Đổi tên | Có | Có | Không |
| Dán, Thư mục mới, Tệp mới | Có | Không | Không |
| Hoàn tác | Có | Có | Có |

Mục gộp "N mục nhỏ" và chính thư mục gốc của Bản đồ không chọn để xóa được.

## Quy tắc an toàn
- Giao diện chỉ gửi `id`; Rust đổi ra đường dẫn như menu hiện nay. Mục đang bị lọc hoặc ẩn không nhận lệnh.
- Tên mà Windows dễ hiểu sai (dấu chấm hoặc dấu cách ở cuối, tên thiết bị) thì từ chối như hiện nay.
- Ổ không có Thùng rác (mạng, một số USB) hoặc file quá to: để Windows hỏi trước khi xóa vĩnh viễn (`FOF_WANTNUKEWARNING`). Mục đã xóa vĩnh viễn không hoàn tác được, app ghi rõ.
- Dán chép vào đúng thư mục nguồn: tạo bản sao tên mới. Dán cắt vào đúng thư mục nguồn: không làm gì.
- Dán sau khi Cắt là di chuyển; xong thì xóa clipboard để không dán lần hai.

## Hoàn tác
Mỗi lệnh ghi một mục nhật ký, chỉ gồm những gì Windows **báo đã làm xong**. Bấm Dừng giữa chừng thì phần đã xong vẫn hoàn tác được.

| Lệnh đã làm | Hoàn tác |
|---|---|
| Đổi tên | Đổi lại tên cũ |
| Tạo mới | Đưa vào Thùng rác |
| Chép | Đưa các bản sao mới tạo vào Thùng rác |
| Di chuyển | Chuyển về thư mục cũ |
| Xóa | Lấy lại từ Thùng rác về chỗ cũ |

- **Ghi đè và gộp thư mục:** file bị "Thay thế" không lấy lại được. Hoàn tác không xóa file thay thế cũng như thư mục đã có từ trước; chỉ xử lý những mục mới tạo và báo "N mục đã ghi đè không khôi phục được".
- **Đã đổi từ lúc đó** (dung lượng hoặc ngày sửa của file khác đi, thư mục mới tạo đã có nội dung, mục không còn ở đó, Thùng rác đã dọn): bỏ qua mục đó và báo số mục bỏ qua.
- **Thư mục chép ra hoặc mới tạo mà sau đó có thêm mục khác bên trong:** bỏ qua cả thư mục.
- **Ổ không có Thùng rác:** hoàn tác không bao giờ xóa vĩnh viễn; mục cần xóa trên ổ đó được bỏ qua.
- **Chỗ cũ đã có file cùng tên:** hộp thoại Windows hỏi.
- Giữ tối đa 50 lệnh *(đề xuất)*. Mục nhật ký đã dùng thì bỏ, kể cả khi chỉ hoàn tác được một phần.

## Tiến trình
- Mỗi lệnh chạy trong **một tiến trình phụ riêng**, xong thì thoát. Chép lâu không chặn lệnh khác, menu chuột phải hay mở file; nhiều lần chép chạy song song được.
- Đóng app lúc đang chép: tiến trình phụ chạy nốt cùng hộp thoại của nó.
- Tiến trình phụ sập giữa chừng: báo lỗi, đọc lại danh sách, không tự chạy lại lệnh.
- Hộp thoại của Windows phải hiện trước cửa sổ app.

## Kiểm thử
- Rust: chạy thật trong thư mục tạm, tắt hộp thoại. Phủ từng lệnh, hoàn tác của nó và từng trường hợp "bỏ qua". Không bao giờ đụng file ngoài thư mục tạm; test xóa dọn mục của mình khỏi Thùng rác.
- Giao diện: phím tắt, đặc biệt là không chạy khi đang gõ; đổi tên tại chỗ; lệnh mờ đúng kiểu xem.
- Người thử tay: hộp thoại trùng tên, tiến độ và Dừng, cắt trong app rồi dán ở File Explorer và ngược lại, xóa trên USB.

## Ràng buộc
Chữ giao diện tiếng Việt. Mở app và duyệt không chậm đi (dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms).

## Để người làm tự quyết
Giao thức giữa app và tiến trình phụ, cách đặt clipboard, cách nhận lại lệnh từ menu Windows, cách chia module.
