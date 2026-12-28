# Đợt 2: tính năng thông minh

Ngày 28/12/2026. Người dùng bảo làm hết, không hỏi lại: mọi lựa chọn dưới đây là do Claude chọn.

**Ràng buộc đã kiểm trên máy:** app không tự tải model. Windows ở máy này chỉ có OCR tiếng Anh và Nhật. LM Studio có một model chat, không có model embedding.

| Mã | Cách làm |
|---|---|
| FIND-5 | Câu thường (Việt, Anh) được đổi sang cú pháp tìm sẵn có (`ext:`, `size:`, `dm:`, tên). Luật, không dùng model. Hiện từng điều kiện đã hiểu, bỏ được; người dùng bấm mới áp dụng. |
| FIND-6 | Tìm theo nghĩa qua máy chủ model **trên máy** (LM Studio, Ollama: `/v1/embeddings`), chỉ gọi `127.0.0.1`. Mặc định tắt; chưa có model thì nói rõ cách bật. Thay cho ONNX Runtime trong thiết kế gốc: không phải kèm model vài trăm MB. |
| FIND-7 | Nút "Tìm chữ trong ảnh": OCR của Windows chạy trong tiến trình phụ, nhớ kết quả theo đường dẫn, cỡ, ngày sửa. So chữ không dấu, nên engine tiếng Anh vẫn tìm được chữ Việt ở mức gần đúng. |
| OPS-16 | Luật: bộ cài cũ, bản chép trùng nội dung `(1)`, thư mục trống, file lẻ cũ chia theo loại. Màn duyệt có ô chọn; chỉ chạy khi bấm Áp dụng, qua đúng đường xóa và di chuyển có hoàn tác. |
| PREV-7 | Tóm tắt: model chat trên máy nếu đã bật, không thì trích những câu chính. File liên quan: cùng thư mục, so từ khóa; không cần model. |
