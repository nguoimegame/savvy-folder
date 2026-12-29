# Sáu trình xem nữa: JSON, ảnh đặc biệt, ebook, 3D, SQLite, email (PREV-13 đến PREV-18)

Ngày 29/12/2026. Người dùng yêu cầu: "làm tiếp các extension nên làm sau". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế. Làm tiếp [bốn trình xem đầu](2026-12-29-bon-trinh-xem-design.md), giữ nguyên các quy ước ở đó.

## Cách làm

| Mã | Extension | Cách làm |
|---|---|---|
| PREV-13 | `savvy-json` | Cây thu gọn được cho `json`, `jsonl`, `ndjson`, `geojson`. Tự đọc thay vì `JSON.parse`, để giữ đúng thứ tự khóa, khóa trùng và số dài hơn 2^53. File sai cú pháp thì báo dòng, cột và hiện chữ gốc |
| PREV-14 | `savvy-photo` | HEIC bằng `libheif` (WebAssembly), TIFF nhiều trang bằng `utif2`, PSD và PSB tự đọc ảnh gộp ở cuối file |
| PREV-15 | `savvy-epub` | Tự đọc ZIP theo đoạn, chỉ giải nén chương đang xem. Có mục lục, nút chương trước và sau |
| PREV-16 | `savvy-3d` | `three.js` cho `stl`, `obj`, `glb`. Kéo để xoay; ghi kích thước và số tam giác. Chỉ vẽ lại khi có thay đổi |
| PREV-17 | `savvy-sqlite` | `sql.js` (WebAssembly) trên bản sao trong bộ nhớ, nên file gốc không bao giờ bị ghi. Chọn bảng, cuộn tới đâu đọc tới đó |
| PREV-18 | `savvy-email` | `postal-mime` đọc `eml`. Hiện người gửi, nội dung, danh sách file đính kèm |

- **HTML lạ** trong email và ebook đi qua `savvy-email/html.js`: dựng lại bằng DOM, chỉ giữ thẻ trình bày, bỏ mọi kiểu và thuộc tính. Link ngoài chỉ hiện địa chỉ thật khi rê chuột.
- **Ảnh ngoài trong email** không tải, nên người gửi không biết thư đã được mở. Ảnh nằm trong thư vẫn hiện.
- **Thư viện nhiều file** được `scripts/vendor-viewers.mjs` gói thành một file bằng `rolldown` có sẵn của Vite. Dòng đầu ghi phiên bản, test so với `ui/package.json`.
- **Giấy phép:** `libheif` là LGPL-3.0, dùng được trong app GPL-3.0; còn lại là MIT, MIT-0.
- **Giải mã ảnh chạy sau khi báo đã mở**, vì ảnh điện thoại đời mới có thể cần hơn 5 giây.

## Không làm

- Lưu hay mở file đính kèm từ email: khung cách ly không ghi file được.
- Dòng dữ liệu SQLite còn nằm trong file `-wal`: trình xem chỉ đọc được file đang chọn.
- Màu của `obj` (file `.mtl` riêng), `gltf` tách file, GLB nén Draco hoặc Meshopt, ảnh KTX2.
- Xem từng lớp của PSD; hồ sơ màu ICC, nên ảnh CMYK có thể lệch màu.
- Sách có khóa bản quyền; font và kiểu riêng của sách.
- `msg` của Outlook: định dạng khác hẳn, chưa ai yêu cầu.
