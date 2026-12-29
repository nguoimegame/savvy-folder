---
name: verify-app
description: Use when building, testing, launching, measuring or packaging SavvyFolder, before claiming a change works, or when the app shows an old UI, a gate script cannot connect ("Không nối được vào app"), or another copy of the app is open.
---

# Build, test và chạy app

Chạy từ gốc repo, trong PowerShell.

## 1. Test (giống CI)

CI tự chạy cho PR khi repo công khai; repo riêng tư thì chỉ chạy khi người dùng bấm tay. Vẫn phải chạy đủ ở máy trước khi mở PR. PR chỉ sửa tài liệu (danh sách ở `.github/workflows/test.yml`) thì CI bỏ qua build và test, ở máy cũng không cần chạy.

Build giao diện trước: Tauri nhúng `ui/dist` lúc biên dịch.

```powershell
npm --prefix ui run build
```

Sau đó chạy hai bộ test, song song được:

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

Chạy song song làm máy tải nặng, test giao diện dựa vào thời gian có thể hỏng (đã gặp ở `App.find.test.tsx`). Có test hỏng thì chạy lại cả bộ giao diện một mình; vẫn hỏng là lỗi thật. Báo cả hai lần chạy.

Khi đang sửa, chạy phần nhỏ: `npm --prefix ui test -- --run App.menu`, `cargo test -p sfe-core --test listing`. Trước khi báo xong thì chạy đủ.

## 2. Build release

```powershell
cargo build --release --workspace
```

Phải là `--workspace`: app cần `sfe-shell-host.exe` và `sfe.exe` nằm cạnh. Đổi `ui/src` thì chạy lại `npm --prefix ui run build` trước, nếu không app hiện giao diện cũ.

## 3. Chạy app thật, tách khỏi bản của người dùng

Người dùng có thể đang mở app. Đặt đủ ba biến trước mọi lệnh mở app hay `gate-*`:

```powershell
$env:SFE_DATA_DIR = "$env:TEMP\sfe-thu\data"; $env:WEBVIEW2_USER_DATA_FOLDER = "$env:TEMP\sfe-thu\webview"; $env:SFE_DEBUG_PORT = "9444"
```

| Biến | Tách cái gì |
|---|---|
| `SFE_DATA_DIR` | `settings.json`, theme, extension |
| `WEBVIEW2_USER_DATA_FOLDER` | `localStorage`, tiến trình WebView2 |
| `SFE_DEBUG_PORT` | Cổng Playwright nối vào (mặc định 9333) |

Biến chỉ sống trong một lần gọi shell, nên đặt chung lệnh với script. Để tự bấm thử, viết script `.mjs` dùng `launch(["--open", dir])` của `scripts/app.mjs`, mẫu là `scripts/gate-menu.mjs`. Chỉ thao tác trên file mẫu tự tạo. Chỉ tắt tiến trình mình mở (`app.close()`), không tắt theo tên.

Khi Playwright đang nối, khung xem PDF chỉ hiện nền tối, không phải lỗi app. Muốn thấy PDF: hẹn giờ bấm chọn file trong trang, gọi `app.browser.close()` để ngắt trước khi file được chọn, rồi chụp cửa sổ từ Windows (`PrintWindow`, cờ 2).

Xem nhanh khi sửa giao diện: `scripts/dev.ps1`. Bản này bỏ phần cắt mạng nên không dùng để kết luận về cách ly.

## 4. Cổng đo, chọn theo chỗ đã sửa

| Đã sửa | Chạy | Ngưỡng |
|---|---|---|
| Danh sách, đọc thư mục | `node scripts/gate-scroll.mjs` | dòng đầu < 100 ms, p95 ≤ 20 ms, RAM < 300 MB |
| Menu chuột phải | `node scripts/gate-menu.mjs` | 50 ms |
| Tìm kiếm | `node scripts/gate-search.mjs` (`--no-idle` bỏ 5 phút chờ đo RAM) | kết quả đầu < 300 ms, RAM < 300 MB |
| Bản đồ dung lượng | `node scripts/gate-space.mjs` (hơn 5 phút) | ô đầu < 500 ms, RAM < 300 MB |
| Extension, CSP, `tauri.conf.json`, `ext_protocol.rs` | `node scripts/check-sandbox.mjs` | `0 lọt, app vẫn phản hồi` |
| Theme, manifest | `cargo run -p sfe-cli -- theme check <file>` / `ext check <thư mục>` | mã thoát 0 |

`gate-scroll` và `gate-search` cần dữ liệu mẫu 100.000 file, tạo một lần:

```powershell
cargo test -p sfe-core --release --test perf -- --ignored
```

Chạy các cổng lần lượt, khi không có build hay test nào khác: chạy chung làm sai số đo.

## 5. Đóng gói

Sau bước 1 và 2: `powershell -ExecutionPolicy Bypass -File scripts/package.ps1`, ra `target\package\SavvyFolder.zip`; rồi `scripts/setup.ps1` ra `SavvyFolder-<bản>-setup.exe`. Thử trình cài bằng `setup.ps1 -App SavvyFolderThu` và chạy với `/S /D=<thư mục thử>`: tên, lối tắt, khóa registry riêng. `install.ps1` và file cài thật cài vào máy người dùng: chỉ chạy khi họ yêu cầu.

## Báo kết quả

Ghi lệnh đã chạy, số test đạt, số đo; và riêng phần **chưa thử** (kéo thả chuột thật, hộp thoại Windows, USB, ổ mạng thường thuộc phần này).

Trước khi phát hành: thử file cài trên máy Windows sạch bằng `scripts/sandbox/start.ps1`, theo `docs/gates/may-sach.md`. Máy dev có sẵn Visual C++ nên không thấy được lỗi thiếu thư viện.
