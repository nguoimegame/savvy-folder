# Nhóm, cột, nhớ kiểu xem (đợt 2C: VIEW-6, 8, 9, 10)

- Nhóm theo Tên, Ngày sửa, Loại, Dung lượng. Lõi xếp theo nhóm trước rồi mới tới cột đang sắp và trả số mục mỗi nhóm. Chưa thu gọn nhóm được.
- Cột: bấm phải hàng tiêu đề để bật/tắt Sửa lần cuối, Ngày tạo, Loại, Dung lượng, Kích thước ảnh, Tác giả; kéo cạnh trái để đổi rộng; kéo tiêu đề này thả lên tiêu đề kia để đổi chỗ. Cột chung cho mọi thư mục. Kéo bằng sự kiện chuột vì Tauri trên Windows chặn kéo-thả HTML5.
- Kích thước ảnh và Tác giả đọc từng dòng đang hiện (trong tiến trình vẽ ảnh), nên không sắp theo được. File chỉ có trên mây bỏ trống để không bị tải về.
- Mỗi thư mục nhớ kiểu xem, cách sắp, cách nhóm (localStorage, 500 thư mục gần nhất). Thư mục chưa đổi gì thì dùng mặc định, như File Explorer.
- Kết quả tìm kiếm giữ ba cột cũ và không nhóm.
