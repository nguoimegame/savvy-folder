# Tìm nội dung, cả máy, thuộc tính, lịch sử (nhóm 6: FIND-1 đến 4)

- Trong ô tìm có nút "Tìm trong nội dung file" và "Tìm trên cả máy": dùng bộ tìm kiếm của Windows (`ISearchFolderItemFactory`, cú pháp AQS của File Explorer) trong tiến trình phụ, tối đa 500 kết quả, 45 giây.
- Chữ thường tìm cả tên lẫn nội dung; `author:`, `tags:`, `datetaken:`… giữ nguyên.
- Bấm đúp một kết quả thì mở thư mục chứa và chọn nó.
- Câu tìm gần đây và đã lưu nhớ trong `localStorage` (`sfe.searches`).
- Giới hạn: nơi Windows chưa lập chỉ mục thì tìm chậm; tìm cả máy dựa vào chỉ mục và có thể bị cắt giờ.
