# Phát hành

## Ra bản mới

1. Nâng phiên bản trong `Cargo.toml`, `src-tauri/tauri.conf.json`, dòng **Status** của README và `.github/ISSUE_TEMPLATE/bug.yml`. Merge vào `main`.
2. Đẩy tag `savvyfolder-<bản>` vào đúng commit đó. Workflow `release` build file cài trên máy của GitHub, rồi tạo bản phát hành **nháp** kèm mã SHA-256.
3. Tải file từ bản nháp, thử trên máy sạch: `scripts/sandbox/start.ps1 -Setup <file>` ([hướng dẫn](gates/may-sach.md)).
4. Viết ghi chú, bấm phát hành.
5. Sửa `RELEASE` trong `scripts/build-site.mjs` (phiên bản, số MB, SHA-256) và merge. Trang giới thiệu đổi nút tải, `latest.json` báo cho người đã bật nhắc bản mới. **Làm sau bước 4**, không thì trang trỏ vào file chưa có.
6. Gửi gói winget (dưới đây).

Chạy tay workflow `release` thì chỉ ra file để thử, không tạo bản phát hành.

Ai tải file về cũng kiểm được nó ra từ mã nguồn trong repo này:

```powershell
gh attestation verify SavvyFolder-0.2.0-setup.exe -R nguoimegame/savvy-folder
```

Bản 0.1.0 và 0.1.1 build trên máy cá nhân, nên không có chứng nhận này.

## winget

```powershell
node scripts/winget.mjs
winget validate target/winget/0.1.1
```

Chép thư mục đó vào `manifests/n/nguoimegame/SavvyFolder/<bản>` trong bản fork của [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) rồi mở PR. Lần đầu Microsoft yêu cầu chủ tài khoản ký CLA. Chỉ gửi sau khi file cài đã phát hành công khai.

## Ký số

Chưa ký. Hướng chọn là [SignPath Foundation](https://signpath.org), miễn phí cho dự án mã nguồn mở.

| Điều kiện của SignPath | Hiện trạng |
|---|---|
| Giấy phép mở, không kèm phần đóng | GPL-3.0-only |
| Đã phát hành, có trang mô tả | Có |
| Build tự động từ mã nguồn, kiểm chứng được | Workflow `release` |
| Mọi file `.exe` ghi cùng tên và phiên bản | `scripts/package.ps1` kiểm |
| Trang chính có mục "Code signing policy" | Có trong README, chưa ghi tên SignPath vì chưa được duyệt |
| Bật xác thực hai lớp cho GitHub và SignPath | Chủ repo tự làm |
| Người phụ trách duyệt tay từng lần ký | Chủ repo tự làm |

Nộp đơn ở [signpath.org/apply](https://signpath.org/apply). Được duyệt thì:

- Thêm bước ký vào `release.yml`: ký ba file `.exe` trước khi đóng gói, rồi ký file cài. Chứng nhận nguồn gốc và SHA-256 phải tính **sau** khi ký.
- Thêm vào README câu SignPath yêu cầu: "Free code signing provided by SignPath.io, certificate by SignPath Foundation".

Chữ ký ghi tên SignPath Foundation, không phải tên người làm app. Ký rồi SmartScreen vẫn có thể cảnh báo trong thời gian đầu.
