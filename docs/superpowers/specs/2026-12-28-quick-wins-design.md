# Đợt 1 của đợt rà thứ ba: thiết kế

Ngày 28/12/2026. Người dùng bảo làm hết, không hỏi lại: mọi lựa chọn dưới đây là do Claude chọn.

| Mã | Cách làm |
|---|---|
| NAV-23 | `useTabs` giữ 10 tab đóng gần nhất (đường dẫn và cách xem). Ctrl Shift T mở lại. Kéo tab ra cửa sổ mới không tính là đóng. |
| WIN-12 | Nút "Terminal" và trong bảng lệnh. Chạy `wt.exe -d .` với thư mục làm việc là thư mục đang xem, không có thì `powershell.exe`. Đường dẫn không đi qua dòng lệnh, vì `wt` coi `;` là ngăn cách lệnh. Trong ZIP thì từ chối. |
| PREV-6 | Space khi đang chọn một mục: lớp xem lớn phủ lên, dùng lại trình xem của khung Chi tiết. Space hay Esc để đóng, mũi tên vẫn đổi mục. File chỉ trên mây không tự tải. |
| VIEW-15 | Tùy chọn "Dung lượng thư mục" trong Kiểu xem, mặc định tắt. Chỉ tính các dòng đang thấy, hai thư mục một lúc; bỏ junction, symlink, file trên mây. Vạch so sánh theo thư mục lớn nhất đã tính. Không sắp xếp theo số này. |
| NAV-22 | Ctrl Shift P mở bảng lệnh, lọc không phân biệt dấu. Ctrl K vẫn là tìm trong thư mục con. |
| OPS-15 | Nút "Đổi tên nhiều…" khi chọn từ hai mục: tìm/thay (có regex), mẫu `{name} {n} {date}`, số bắt đầu, đổi chữ hoa/thường, xem trước từng dòng. Tên trùng hay không hợp lệ thì khóa nút Áp dụng. Rust kiểm lại rồi chạy thành một mục hoàn tác. F2 giữ cách cũ. |
| NAV-21 | Khung thứ hai là danh sách gọn (đường dẫn, lên cha, bảng). Ctrl Shift D hoặc nút "Hai khung". Bấm vào khung nào thì phím vào khung đó. "Chép sang khung kia" (Ctrl Shift 0 không dùng; phím F6 chép, Shift F6 chuyển). Khung thứ hai có Enter, Backspace, sao chép, cắt, dán, xóa, kéo thả; không có Bản đồ, tìm kiếm, tab. |
