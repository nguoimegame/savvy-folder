# Bốn trình xem có sẵn: Mã nguồn, Markdown, Bảng CSV, Font (PREV-9 đến PREV-12)

Ngày 29/12/2026. Người dùng yêu cầu: "làm 4 extension đầu và đóng gói kèm app". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế.

**Mục tiêu:** trình xem Văn bản chỉ đổ chữ thô. Code cần màu, Markdown và CSV cần được định dạng, font cần xem thử được.

## Cách làm

| Mã | Extension | Cách làm |
|---|---|---|
| PREV-9 | `savvy-code` | `highlight.js`, số dòng, màu lấy từ theme. Hiện chữ trước, tô màu sau. Trên 300.000 ký tự, hoặc có chuỗi chữ liền từ 1.000 ký tự, thì không tô. File có dòng trên 1.000 ký tự thì xuống dòng và ẩn số dòng |
| PREV-10 | `savvy-markdown` | `marked` tách cú pháp, rồi tự dựng DOM. Khối code dùng chung phần tô màu của `savvy-code` |
| PREV-11 | `savvy-csv` | Tự đọc CSV. Tự nhận dấu `,` `;` tab `\|` và dòng `sep=`. Bấm tiêu đề để sắp tăng, giảm, rồi về thứ tự gốc. Hiểu số kiểu `1.234,5` và `1,234.5`. Cuộn tới đâu vẽ tới đó, tối đa 500 cột |
| PREV-12 | `savvy-font` | Câu mẫu tiếng Việt ở 6 cỡ, và báo font thiếu chữ tiếng Việt nào hoặc không có chữ Latin |

- **Mã có tiền tố `savvy-`** để không trùng extension người dùng đã viết: trùng mã thì extension của họ bị từ chối. Trình xem của người dùng vẫn thắng cho cùng đuôi file.
- **Thư viện** khai báo ở `ui/package.json`, nên giấy phép tự vào gói cài. `scripts/vendor-viewers.mjs` chép bản dùng vào `extensions/`; test báo nếu hai bản lệch nhau.
- **Markdown không ghép chuỗi HTML.** HTML viết thẳng trong file chỉ còn phần chữ và tên ảnh. Link ngoài chỉ hiện địa chỉ khi rê chuột, ảnh ngoài chỉ hiện tên, vì khung cách ly không có mạng và không đọc được file khác.
- **Tìm chữ font còn thiếu:** đo bề rộng với hai font dự phòng khác nhau; bề rộng đổi nghĩa là chữ đó được vẽ bằng font dự phòng. Cách này chạy được cả với `woff2`. Kết quả là chữ mà trình duyệt vẽ được, kể cả chữ ghép từ chữ gốc và dấu rời.
- **SDK có thêm `ctx.lang`** (`"vi"` hoặc `"en"`) để trình xem viết chữ theo ngôn ngữ của app.
- Trình xem Văn bản chỉ còn `txt`, `log`.

## Không làm

- Excel dạng bảng, Word giữ định dạng: app luôn dùng trình xem viết sẵn cho Office; là việc khác.
- Hiện ảnh nằm cạnh file Markdown: phải cho trình xem đọc file khác, phá cách ly.
- Nút chuyển Markdown sang chữ gốc, sửa file ngay trong khung xem: chưa ai yêu cầu.
- Font `ttc`: trình duyệt không nạp được từ bộ nhớ.
