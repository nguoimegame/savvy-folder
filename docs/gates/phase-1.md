# Kết quả các cổng giai đoạn 1

Máy đo: i7-13700, 32 GB RAM, SSD NVMe, Windows 11. Bản release.

## Cổng 1: danh sách 100.000 file (25/12/2026)

| Đo | Kết quả | Mục tiêu | |
|---|---|---|---|
| Hiện dòng đầu, thư mục đã trong cache (trung vị 5 lần) | 38 ms | dưới 100 ms | đạt |
| Cuộn 8 dòng mỗi khung hình trong 5 giây, p95 một khung | 18,1 ms (trung vị 17,6) | tối đa 20 ms | đạt |
| RAM khi rảnh, private working set, 7 tiến trình | 200 MB | dưới 300 MB | đạt |

11 trên 285 khung hình có dòng xám chờ dữ liệu khi cuộn nhanh như vậy (khoảng 17.000 px/giây).

Lõi Rust riêng (`cargo test -p sfe-core --release --test perf -- --ignored`): kết quả đầu 13 ms, đọc xong 393 ms, đổi cách sắp xếp 20 ms.

Đo lại: `node scripts/gate-scroll.mjs` (đặt `CARGO_TARGET_DIR` nếu build ở nơi khác).

## Cổng 2: menu chuột phải (25/12/2026)

**Đạt.** Trong app thật, bấm phải một file hiện menu của Windows kèm icon: WinRAR, TortoiseGit, Notepad++, Open with Code, Edit with IntelliJ IDEA, Send with Quick Share, Scan with Microsoft Defender. Chọn Properties thì hộp thoại mở đúng file.

- Máy này không cài 7-Zip; TortoiseGit được dùng làm mẫu (`SFE_EXPECT_MENU=TortoiseGit cargo test -p sfe-shell`).
- Cách thử: bấm phải qua WebView2 debugging, rồi gửi phím cho riêng tiến trình `sfe-shell-host.exe`. Chưa có người thử bằng chuột thật (ví dụ bấm ra ngoài để đóng menu).
- Build bản phát hành phải gồm cả host: `cargo build --release -p smart-file-explorer -p sfe-shell -p sfe-cli`.

## Cổng 3: kéo file sang app khác

**Chưa xác nhận: cần người kéo bằng chuột thật.** Code đã có (`src-tauri/src/drag_out.rs`, chỉ sao chép), test giao diện cho việc chọn dòng nào được kéo đã đạt, bản release build được. Chưa có lần kéo thả thật nào.

Cần thử, với thư mục chỉ có file mẫu:

1. Kéo một file vào File Explorer: có bản sao, file gốc còn nguyên.
2. Kéo một file văn bản vào Notepad: Notepad mở file đó.
3. Đang kéo thì nhấn Esc: không có gì xảy ra.
4. Chọn nhiều file (Ctrl + bấm) rồi kéo: tất cả đi cùng.

## Cách ly trình xem (25/12/2026)

**Đạt:** `node scripts/check-sandbox.mjs` trả về `0 lọt, app vẫn phản hồi` (bấm dòng khác trong lúc trình xem treo: 24 ms; sau 5 giây khung xem báo lỗi).

CSP của extension không đủ một mình. Đối chứng khi bỏ phần cắt mạng trong `tauri.conf.json`: 7 đường rò tới máy chủ đếm (`preconnect`, WebRTC qua UDP và TCP, iframe tự chuyển trang, cả từ iframe con do extension tạo). Vì vậy trình duyệt nhúng của app bị cắt mạng bằng `additionalBrowserArgs`: proxy chết, không phân giải tên miền, WebRTC không dùng UDP ngoài proxy.

Chưa đo được: truy vấn DNS (bài thử chạy trên địa chỉ IP).

Tauri có tiêm cầu nối IPC vào iframe, nhưng lệnh gọi từ đó không tới được Rust (đã kiểm tra bằng `set_theme`, có đối chứng từ khung chính).

## Toàn bộ sau khi thêm AI, Cài đặt và tài liệu (25/12/2026)

| Đo | Kết quả |
|---|---|
| `cargo test --workspace` | 71 đạt, 0 hỏng (bài đo 100.000 file chạy riêng) |
| `npm --prefix ui test -- --run` | 39 đạt, 0 hỏng |
| Cổng 1 đo lại | dòng đầu 37 ms, p95 18,3 ms, RAM 204 MB |
| Cách ly trình xem đo lại | 0 lọt, app vẫn phản hồi |
| Ví dụ CSV chép đúng từ `docs/extending/viewer.md` | `sfe ext check` hợp lệ, hiện thành bảng trong app |
| Cài đặt trong app thật | bật AI và thêm thư mục ghi đúng `settings.json`; thư mục sai báo lỗi |

Chưa thử: nút "Chép cấu hình MCP" với clipboard thật, và nối một ứng dụng AI thật vào `sfe mcp` (test dùng client MCP của `rmcp`).

## Sau review toàn nhánh (25/12/2026)

Sửa 1 lỗi nghiêm trọng và 8 lỗi quan trọng. Đo lại: `cargo test --workspace` 85 đạt, giao diện 45 đạt, dòng đầu 37 ms, p95 18,2 ms, RAM 202 MB, cách ly 0 lọt.

Kiểm trong app thật:

- File tên kết thúc bằng dấu chấm: không mở menu cho nó, hiện lý do. Thư mục tên `kho.` mở đúng chính nó.
- Bấm đúp một file `.cmd`: Windows chạy nó.
- Sau lệnh Properties từ menu thật: thư mục được đọc lại, giữ vị trí cuộn và mục đang chọn.
