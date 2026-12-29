# Đợt tính năng thông minh thứ hai

Ngày 29/12/2026. Người dùng bảo làm lần lượt 8 mục cho đến khi xong: mọi lựa chọn dưới đây là do Claude chọn.

**Chung:** mọi thứ chạy trên máy này. App chỉ đổi file khi người dùng chọn và bấm xác nhận; di chuyển và xóa đi qua `FileOp` nên hoàn tác được. File chỉ có trên mây, mục ẩn, mục hệ thống và liên kết không bị đọc hay đụng tới.

| Mã | Cách làm | Cách khác đã cân nhắc |
|---|---|---|
| FIND-9 | Chỉ mục nền, **tắt sẵn**. Người dùng chọn thư mục. Một luồng nền đọc ảnh, PDF (OCR) và tài liệu (vector, nếu đã bật model embedding) thành từng đợt nhỏ, chỉ khi máy rảnh 60 giây. Dùng chung bộ nhớ đệm `ocr.json`, `embed-*.json` với tìm kiếm; ghi thì gộp dưới khóa. Tìm kiếm chỉ còn giới hạn số file **chưa đọc**, file đã đọc thì xét hết. | Dịch vụ Windows chạy cả khi đóng app (thêm cài đặt, quyền); đọc ngay khi file đổi (phải theo dõi cả cây). |
| OPS-23 | Luật sắp xếp trong Cài đặt: thư mục nguồn, điều kiện (đuôi, chữ trong tên, chữ trong nội dung, số ngày tuổi), đích có `{nam}`, `{thang}`. Chỉ xét file nằm ngay trong thư mục nguồn, luật đầu khớp thì lấy. Mở thư mục có file khớp thì hiện nút "N file khớp luật"; bấm ra danh sách có ô chọn. | Tự chuyển không hỏi (dễ mất file khỏi chỗ người dùng tìm). |
| OPS-24 | "Gợi ý tên theo nội dung" cho các file đang chọn: chữ của file (văn bản, Office; ảnh và PDF qua OCR) → model chat nếu đã bật, không thì lấy ngày và dòng đầu có nghĩa. Hộp thoại sửa được từng tên; đổi qua đúng đường đổi tên hàng loạt. | Đổi thẳng không xem trước. |
| VIEW-22 | Quét xong một thư mục ở Bản đồ thì lưu cỡ các thư mục con từ 10 MB, giữ 8 ảnh chụp, cách nhau ít nhất 1 ngày. "Cái gì vừa phình ra?" so lần quét này với ảnh chụp cũ, liệt kê chỗ tăng nhiều nhất. | Quét định kỳ ngầm (tốn đĩa). |
| FIND-10 | Ảnh gần giống: dHash 64 bit trong tiến trình phụ, nhóm khi khác nhau ≤ 6 bit; gợi ý giữ tấm nhiều điểm ảnh nhất. Chọn tấm bỏ thì vào Thùng rác. | Model nhận dạng ảnh (phải tải model). |
| OPS-25 | Nhớ nơi đã chuyển tới theo đuôi file (`moves.json`). Menu chuột phải có "Chuyển đến …" cho 3 thư mục hợp nhất (nhiều lần và mới). | Đoán bằng model. |
| FIND-11 | Gom file cùng thư mục, cùng đuôi, tên chỉ khác đuôi phiên bản (`v2`, `final`, `(1)`, `bản sao`, ngày). Đánh dấu bản mới nhất, so khác biệt phần chữ theo dòng, bỏ bản cũ vào Thùng rác. | So nội dung mọi cặp file (chậm, dễ nhầm). |
| PREV-19 | Đọc luồng `Zone.Identifier` mà trình duyệt ghi: khung chi tiết hiện trang đã tải, tìm các file cùng trang; luật OPS-23 có thêm điều kiện "tải từ trang". | Lưu lịch sử tải riêng (chỉ có từ lúc app chạy). |

## Không làm

- Tự chuyển, đổi tên hay xóa khi người dùng chưa xác nhận.
- Gửi nội dung hay tên file ra khỏi máy.
- Đọc chữ trong PDF quá trang đầu: trang đầu đủ để nhận ra tài liệu.
- Chỉ mục cho ổ mạng: đọc chậm và ổ có thể mất bất cứ lúc nào.
