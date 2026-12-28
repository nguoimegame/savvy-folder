# Giải phóng dung lượng ổ đĩa (WIN-13)

Ngày 29/12/2026. Người dùng yêu cầu: "thêm chức năng free up disk space giống như của window". Các lựa chọn dưới đây do Claude chọn, theo lời dặn tự quyết thiết kế.

**Mục tiêu:** từ một ổ đĩa, thấy ngay có bao nhiêu rác xóa được theo từng loại, đánh dấu rồi xóa, như Disk Cleanup của Windows.

## Cách tiếp cận

| Cách | Được | Mất |
|---|---|---|
| **App tự quét danh sách loại rác cố định; phần cần quyền quản trị mở Disk Cleanup (chọn)** | Biết chắc xóa gì, test được, chữ tiếng Việt | Ít loại hơn Windows ở phần không cần quyền |
| Gọi các bộ dọn COM (`IEmptyVolumeCache`) của Windows | Đủ loại như Windows | Mỗi bộ dọn là mã ngoài, không biết trước xóa gì (có bộ xóa cả Tải xuống), không test an toàn được |
| Chỉ mở `cleanmgr.exe` | Rất ít việc | Không phải chức năng của app |

## Cách làm

| Phần | Cách làm |
|---|---|
| Mở | Menu chuột phải của ổ ở cột trái: "Giải phóng dung lượng…". Bảng lệnh: cùng tên, cho ổ của thư mục đang mở (không có thì `C:`) |
| Hộp thoại | Mỗi loại một dòng: ô đánh dấu, tên, giải thích, dung lượng. Loại rỗng không hiện. Nút "Xóa vĩnh viễn (tổng)" |
| File tạm | `%LOCALAPPDATA%\Temp`, chỉ file được tạo và sửa quá 7 ngày (luật của Disk Cleanup). Chọn sẵn |
| Ảnh thu nhỏ | `thumbcache_*.db` của Explorer. Chọn sẵn; Windows tự tạo lại |
| Bộ đệm đồ họa | `D3DSCache`. Chọn sẵn |
| File Internet tạm | Chỉ `INetCache\IE`. Các thư mục bên cạnh giữ file đính kèm đang mở của Outlook, Word nên không đụng. Chọn sẵn |
| Báo cáo lỗi | `WER`, `CrashDumps`. Không chọn sẵn: người viết phần mềm có thể cần |
| Thùng rác | Của riêng ổ đó. Không chọn sẵn: là dữ liệu của người dùng |
| File hệ thống | Nút "Dọn file hệ thống…" ở ổ hệ thống mở Disk Cleanup bằng quyền quản trị (Windows Update, bản Windows cũ…) |

- Quét và xóa dùng chung một vòng duyệt, nên số hiện ra là số sẽ xóa.
- Không đi theo junction, symlink. File đang được dùng thì để lại và báo số lượng.
- Xóa hẳn, không qua Thùng rác, vì vào Thùng rác thì không trống thêm chỗ nào. Hộp thoại nói rõ điều này.
- Giao diện chỉ gửi tên loại, không gửi đường dẫn.

## Không làm

- Dọn thư mục Tải xuống: là file của người dùng. Đã có "Dọn thư mục này" và "Tìm file trùng", đều hoàn tác được.
- Tự dọn theo lịch (Storage Sense): Windows đã có.
- `%TEMP%` đã chuyển sang chỗ khác: biến này có thể trỏ vào bất kỳ thư mục nào, xóa theo nó không an toàn.
