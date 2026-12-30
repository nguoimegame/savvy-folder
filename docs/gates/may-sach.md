# Thử cài trên máy sạch

Dùng Windows Sandbox: mỗi lần mở là một máy Windows mới, đóng lại là xóa hết. Mất khoảng 15 phút. Làm trước mỗi lần phát hành.

## Chuẩn bị, một lần

Cần Windows 11 Pro, Enterprise hoặc Education, và ảo hóa đã bật trong BIOS. Mở PowerShell **bằng quyền quản trị**:

```powershell
Enable-WindowsOptionalFeature -Online -All -FeatureName Containers-DisposableClientVM
```

Rồi khởi động lại máy.

## Chạy

Thử bản đã phát hành, tải từ savvyfolder.com như người dùng thật:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/sandbox/start.ps1
```

Thử file vừa build, chưa phát hành:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/sandbox/start.ps1 -Setup target\package\SavvyFolder-0.1.1-setup.exe
```

Sandbox mở lên kèm một cửa sổ PowerShell dẫn từng bước. Làm theo rồi trả lời `c` (có), `k` (không) hoặc `b` (bỏ qua). Báo cáo ghi vào `target\sandbox\out` trên máy thật, còn lại sau khi đóng Sandbox.

## Thử những gì

| Bước | Script tự kiểm | Người xem |
|---|---|---|
| Máy | Bản Windows, WebView2, chưa có app | |
| Tải | Mã SHA-256, dấu tải từ Internet, chữ ký | Nút tải, cảnh báo SmartScreen |
| Cài | Đủ file, lối tắt, mục gỡ | Không hỏi quyền quản trị |
| Mở, dùng | Cửa sổ phản hồi, file mẫu còn nguyên | Tên có dấu, tìm kiếm, xem trước, ZIP, chuột phải, hoàn tác |
| Mặc định | Registry | Bấm đúp thư mục, Win E |
| Gỡ khi đang là mặc định | Sạch file, sạch registry, giữ thiết lập | Nhắc đóng app, thư mục mở lại bằng File Explorer |
| Ổn định | Nhật ký sập, treo của Windows | |

## Sandbox không thay được

- **Tài khoản thường:** Sandbox luôn đăng nhập bằng quyền quản trị. "Không hiện UAC" là dấu hiệu tốt, chưa phải bằng chứng.
- **WebView2:** Sandbox lấy file từ máy thật nhưng registry từ ảnh gốc, nên hai bên có thể lệch phiên bản và app báo "Could not find the WebView2 Runtime" (gặp ngày 30/12/2026). Script tự chữa và ghi vào báo cáo. Vì vậy Sandbox không cho biết máy thật có sẵn WebView2 hay không.
- **Phần cứng thật:** card đồ họa, nhiều màn hình, OneDrive đã đăng nhập, ổ mạng, USB.
- **Uy tín SmartScreen:** thay đổi theo thời gian và số lượt tải, nên lần sau có thể khác.

## Kết quả

Chưa có lượt nào tự làm tay hết kịch bản.

| Ngày | Bản | Kết quả |
|---|---|---|
| 30/12/2026 | 0.1.0 | Hỏng: `sfe-shell-host.exe` báo thiếu `VCRUNTIME140.dll`. Sửa ở 0.1.1 ([PR 97](https://github.com/nguoimegame/savvy-folder/pull/97)) |
| 30/12/2026 | Bản sửa trước khi ra 0.1.1 | Hết hộp lỗi. Chưa thử đặt mặc định và gỡ |
| 30/12/2026 | 0.1.1 | Cài, mở, dùng, đặt mặc định: đạt. Gỡ im lặng (`uninstall.exe /S`, do Claude chạy): app đang mở thì không gỡ, đóng app thì gỡ sạch và thư mục mở lại bằng File Explorer. Không có lần sập nào |
| 30/12/2026 | 0.2.0 | Đạt, do script của Claude tự bấm, không phải người thử. Cài mới và cài đè lên 0.1.1 bằng cửa sổ: app đang mở thì trình cài nhắc đóng. Cài đè giữ thiết lập và lựa chọn mặc định. Xem trước, tìm không dấu, ZIP, xóa rồi Ctrl Z, hỏi bản mới từ savvyfolder.com: đạt. Gỡ khi app đang mở và đang là mặc định: có nhắc đóng app, gỡ sạch, thư mục mở lại bằng File Explorer. Không có lần sập nào |

Chưa thử với 0.2.0: tải bằng trình duyệt (nên chưa biết cảnh báo SmartScreen), hộp xin quyền (Sandbox tắt UAC), phím Win E, menu chuột phải, đổi tên rồi Ctrl Z, mở từ Start. Chữ "đang chạy, hãy đóng app" của trình cài chỉ có tiếng Việt và tiếng Anh, nên máy tiếng Nhật thấy câu tiếng Anh.
