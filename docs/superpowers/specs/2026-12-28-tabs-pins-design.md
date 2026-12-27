# Tab, cửa sổ mới, ghim thư mục: bản thiết kế

Ngày 28/12/2026. Trạng thái: **đã duyệt**. Đợt 1A của `docs/feature-tracking.md` (NAV-1, 2, 3, 7).
Mục ghi *(đề xuất)* là do Claude chọn.

## Mục đích
Mở nhiều thư mục cùng lúc và quay lại nhanh chỗ hay dùng, như File Explorer.

## Làm
- **Tab:** dải tab trên thanh địa chỉ. `Ctrl T` mở tab mới ở thư mục đang xem, `Ctrl W` đóng, `Ctrl Tab` / `Ctrl Shift Tab` chuyển. Bấm chuột giữa vào thư mục (danh sách, cột trái, đường dẫn) để mở trong tab mới mà không chuyển sang. Bấm chuột giữa vào tab để đóng. Đóng tab cuối cùng thì đóng cửa sổ.
- Mỗi tab giữ: đường dẫn, lịch sử Quay lại/Tiến, sắp xếp, hiện file ẩn, kiểu xem, bộ lọc, câu tìm, mục đang chọn và vị trí cuộn *(đề xuất)*.
- **Menu chuột phải** trên thư mục (cả ở cột trái): "Mở trong tab mới", "Mở trong cửa sổ mới", "Ghim vào cột trái" hoặc "Bỏ ghim".
- **Cửa sổ mới:** `Ctrl N`. Chạy thêm một bản app với `--open <thư mục>`.
- **Ghim:** mục ghim nằm dưới các thư mục có sẵn ở cột trái, lưu trong `settings.json`. Thư mục ghim không còn thì vẫn hiện, bấm vào báo lỗi như thư mục thường *(đề xuất)*.
- **Nhớ tab:** mở app không có `--open` thì mở lại các tab và tab đang xem. Chỉ lưu đường dẫn, sắp xếp và hiện file ẩn *(đề xuất)*. Cửa sổ mở bằng `--open` không đọc cũng không ghi danh sách này.

## Không làm
Kéo đổi thứ tự tab, kéo tab ra thành cửa sổ, mở lại tab vừa đóng, kéo thả thư mục vào mục ghim.

**Coi là thất bại nếu** một lệnh (xóa, dán, đổi tên) chạy vào thư mục của tab khác, hoặc mở app chậm hơn thấy rõ.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **Chỉ tab đang xem mở phiên, chuyển tab thì đọc lại (đã chọn)** | Không sửa phần phiên trong Rust, không tốn thêm RAM, danh sách luôn mới | Thư mục rất lớn phải chờ; Bản đồ và tìm kiếm có thể quét lại |
| Giữ phiên cho từng tab | Chuyển tức thì | Sửa phần quản lý phiên, RAM tăng theo số tab |

## Kỹ thuật *(đề xuất)*
- Trạng thái tab nằm ở giao diện. Nhớ tab bằng `localStorage` của WebView2, không thêm lệnh Rust.
- Ghim: `Settings.pins` và các lệnh `pin`, `unpin`; `places` trả thêm `pinned`.
- Lệnh `new_window(path)` chạy `current_exe --open <path>`.
