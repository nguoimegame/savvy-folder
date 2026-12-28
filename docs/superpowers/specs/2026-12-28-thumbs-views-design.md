# Ảnh thu nhỏ, icon thật, các kiểu xem (đợt 2B: VIEW-2 đến 5)

- Ảnh do `IShellItemImageFactory` vẽ, trong `sfe-shell-host.exe --thumbs` riêng: trình vẽ của app khác lỗi hay treo (quá 10 giây) thì chỉ tiến trình đó bị bỏ. Cách khác (vẽ ngay trong app) nhanh hơn chút nhưng một extension hỏng làm sập cả app.
- File chỉ có trên mây chỉ lấy icon, để không bị tải về. Thư mục giữ icon theo giao diện của app.
- Kiểu xem: Chi tiết, Gọn, Danh sách nhiều cột, Icon vừa/lớn/rất lớn, Ô, Nội dung. Đổi ở "Kiểu xem" hoặc Ctrl Shift 1,2,3,5,6,7,8,9. Mỗi tab nhớ kiểu xem. "Danh sách nhiều cột" xếp theo hàng (File Explorer xếp theo cột) để dùng chung cách cuộn; không làm "Icon nhỏ" vì sẽ trùng kiểu này.
