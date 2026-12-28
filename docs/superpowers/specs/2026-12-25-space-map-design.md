# Bản đồ dung lượng: bản thiết kế

Ngày 25/12/2026. Bổ sung cho `2026-12-25-smart-file-explorer-design.md` và `2026-12-25-browse-ui-design.md`.
Tham khảo: SpaceSniffer, https://www.uderzo.it/main_products/space_sniffer/

**Bạn đã chọn:** bản đồ là kiểu xem thứ hai của thư mục đang mở, và **chỉ quét khi chuyển sang kiểu xem này**. Mục ghi *(đề xuất)* là do Claude chọn.

## Mục đích
Nhìn một lần là thấy thứ gì đang chiếm ổ đĩa *(đề xuất, suy từ yêu cầu "giống SpaceSniffer")*. Mỗi thư mục, file là một ô; ô càng to thì càng tốn chỗ.

## Không làm
- Gắn thẻ màu, xuất báo cáo, luồng dữ liệu ẩn NTFS, kéo thả từ bản đồ, cửa sổ riêng, chọn nhiều ô, công cụ dung lượng cho AI.
- App không tự xóa hay sửa file. Việc xóa đi qua menu chuột phải của Windows.

**Coi là thất bại nếu** mở app hoặc duyệt ở Danh sách bị chậm đi vì bản đồ.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **Kiểu xem thứ hai, quét khi chuyển sang (đã chọn)** | Dùng chung đường dẫn, khung chi tiết; Danh sách không tốn gì thêm | Lần đầu mở bản đồ phải chờ quét |
| Kiểu xem thứ hai, quét ngầm sẵn | Mở bản đồ là có ngay | Tốn ổ đĩa và RAM cả khi không dùng |
| Cửa sổ riêng như SpaceSniffer | Xem song song được | Phải làm thêm điều hướng riêng |

## Khi nào quét
| Lúc | App làm gì |
|---|---|
| Mở app, duyệt ở Danh sách | Không quét, không theo dõi. App luôn mở ở Danh sách, không nhớ kiểu xem lần trước *(đề xuất)* |
| Bấm **Bản đồ** | Quét thư mục đang mở và mọi cấp bên dưới |
| Đi vào thư mục con trong vùng đã quét | Dùng lại kết quả, không quét lại |
| Đi ra ngoài vùng đã quét (kể cả lên cha) | Dừng lần quét cũ, quét thư mục mới |
| Bấm **Dừng** | Giữ phần đã quét, ghi "Đã dừng" |
| F5 | Quét lại từ đầu |
| Về **Danh sách** | Dừng quét và ngừng theo dõi ngay. Kết quả quét xong được giữ 5 phút rồi trả RAM; quét dở thì bỏ *(đề xuất)* |
| Quay lại Bản đồ trong 5 phút | Hiện kết quả cũ kèm "Quét lúc 10:32, F5 để quét lại" |

Luồng quét chạy ở mức ưu tiên thấp, dùng nửa số lõi, tối đa 8 luồng.

## Giao diện
```
[←][→][↑]  D: › WorkSpace     [Danh sách | Bản đồ]  [*.mp4;>100mb]
Đang quét… 182 GB, 120.400 file   [Dừng]          Số cấp [−] 3 [+]
┌ Video 96 GB ─────────┬ node_modules 41 GB ┐
│ phim.mkv │ quay.mp4  │                    │
│          ├───────────┼ Ảnh 22 GB ─────────┤
└──────────┴───────────┴────────────────────┘
```
- **Chuột:** bấm để chọn, bấm đúp để vào thư mục hoặc mở file, chuột phải ra menu Windows. Rê chuột hiện tên và dung lượng.
- **Bàn phím:** mũi tên sang ô kế bên, Enter mở, `+` `-` đổi số cấp, Esc bỏ chọn. Quay lại, Lên cha, Ctrl L, Ctrl F như ở Danh sách.
- **Số cấp:** mặc định 3, từ 1 đến 8.
- **Ô quá nhỏ** gộp thành một ô "N mục nhỏ" trong từng thư mục.
- **Màu** theo loại file, lấy từ theme đang dùng.
- **Khung chi tiết:** tên, loại, dung lượng, số file, ngày sửa. Bản đầu chưa có xem trước nội dung ở Bản đồ *(đề xuất)*.
- **Hiện file ẩn** không áp dụng: file ẩn vẫn chiếm chỗ nên luôn được tính, nút này tắt đi.

## Lọc
Dùng chung ô lọc. Khi ở Bản đồ, ô nhận cú pháp kiểu SpaceSniffer, ghép bằng `;`:

| Viết | Nghĩa |
|---|---|
| `*.jpg;*.png` | File khớp một trong các mẫu |
| `bao cao` | Tên có chứa chữ này, không phân biệt dấu |
| `\|*.jpg` | Bỏ các file này |
| `>1mb` `<500kb` | Dung lượng (b, kb, mb, gb, tb; 1 kb = 1024 byte) |
| `>2years` `<3months` | Sửa lần cuối cách đây hơn, chưa tới (days, weeks, months, years) |

Mẫu tên ghép kiểu "hoặc", các điều kiện còn lại phải đúng hết. Viết sai thì báo lỗi và giữ bản đồ đang hiện. Lọc không quét lại.

## Cập nhật khi file thay đổi
Chỉ chạy khi đang ở Bản đồ. Gom thay đổi mỗi 500 ms, đọc lại đúng thư mục bị đổi, ô đổi cỡ và nháy nhẹ (không nháy khi Windows tắt hiệu ứng). Thay đổi quá dồn dập hoặc ổ không hỗ trợ thì ghi "Có thể đã cũ, F5 để quét lại".

## Cách tính số
- Dung lượng là độ dài file. File nén hoặc sparse của NTFS thực tế có thể chiếm ít hơn.
- File chỉ có trên đám mây tính là 0 và không bị tải về. Thư mục OneDrive vẫn được đi vào.
- Không đi theo junction và symlink.
- File có nhiều liên kết cứng (nhiều nhất trong `C:\Windows\WinSxS`) bị tính nhiều lần, nên tổng của ổ C có thể cao hơn thực tế.
- Thư mục không có quyền đọc có ô gạch chéo, tổng số ghi ở dòng trạng thái.
- Ở gốc ổ, khi không lọc, có ô "Còn trống".

## Kỹ thuật
Rust giữ cả cây và tính vị trí từng ô; React chỉ nhận các ô nhìn thấy (tối đa 4.000) và vẽ lên một canvas. Không thêm gói phụ thuộc mới.

## Mục tiêu
| Việc | Mục tiêu |
|---|---|
| Danh sách | Giữ nguyên: dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms |
| Ô đầu tiên sau khi bấm Bản đồ, thư mục đã có trong cache | dưới 500 ms |
| Tính lại các ô với cây 100.000 file | dưới 50 ms |
| RAM rảnh 5 phút sau khi rời Bản đồ | dưới 300 MB |

Chưa đo tốc độ quét cả ổ; sẽ đo ở bước cuối.

## Để người làm tự quyết
Cấu trúc cây trong bộ nhớ, cách chia việc giữa các luồng, chi tiết vẽ canvas.
