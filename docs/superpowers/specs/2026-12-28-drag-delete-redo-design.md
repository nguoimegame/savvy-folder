# Kéo thả, xóa vĩnh viễn, làm lại (đợt 4A: OPS-1 đến 5)

- Thả vào: dòng thư mục, chỗ trống của bảng, cây bên trái, đường dẫn, tab. Cùng ổ thì dời, khác ổ thì chép; Ctrl là chép, Shift là dời. Thả lại đúng chỗ cũ hay vào chính nó thì không làm gì. Hoàn tác được. Chưa thả được vào Bản đồ và kết quả tìm kiếm.
- Kéo ra: `SHDoDragDrop` thay crate `drag`, cho phép chép, dời, tạo lối tắt. App không bao giờ xóa file nguồn: nơi nhận tự dời.
- Shift Delete: app hỏi (con trỏ ở Hủy) rồi mới xóa không qua Thùng rác. Không vào nhật ký hoàn tác.
- Ctrl Y làm lại lệnh vừa hoàn tác, chỉ khi hoàn tác trọn vẹn; lệnh mới thì bỏ hàng chờ làm lại.
