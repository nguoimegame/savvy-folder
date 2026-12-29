# SavvyFolder

**Tiếng Việt** | [English](README.en.md) | [savvyfolder.com](https://savvyfolder.com)

Trình duyệt file cho Windows 11, viết bằng Rust (Tauri 2) và React. Mục tiêu là dùng thay cửa sổ File Explorer hằng ngày: mở thư mục lớn nhanh, tìm file không cần gõ dấu, và hoàn tác được khi lỡ tay.

![SavvyFolder](docs/images/app.png)

**Trạng thái:** bản 0.1.0, đang phát triển. Chỉ chạy trên Windows. Giao diện có 88 ngôn ngữ.

- [So với File Explorer](#so-với-file-explorer)
- [Tính năng](#tính-năng)
- [Cài đặt](#cài-đặt)
- [Phím tắt](#phím-tắt)
- [Riêng tư và an toàn](#riêng-tư-và-an-toàn)
- [Mở rộng](#mở-rộng)
- [Phát triển](#phát-triển)
- [Giới hạn đã biết](#giới-hạn-đã-biết)
- [Giấy phép](#giấy-phép)

## So với File Explorer

Bảy lần đo, cùng thư mục, cùng cỡ cửa sổ. Số là trung vị, trong ngoặc là lần nhanh nhất và chậm nhất.

| Việc | App này | File Explorer | Kết quả |
|---|---|---|---|
| Mở cửa sổ mới, thư mục 5.000 file | **609 ms** (556–623) | 673 ms (638–694) | App nhanh hơn chút ít |
| Mở thư mục 5.000 file | 227 ms (208–258) | **187 ms** (158–271) | File Explorer nhanh hơn chút ít |
| Mở thư mục 100.000 file | **242 ms** (224–284) | 923 ms (774–1.016) | App nhanh gấp 3,8 lần |
| Đảo thứ tự tên, 100.000 file | **119 ms** (99–124) | 466 ms (409–485) | App nhanh gấp 3,9 lần |
| Tìm 1 file trong 100.000 file, chưa lập chỉ mục | **98 ms** (91–128) | 2.704 ms (2.096–2.727) | App nhanh gấp 27 lần |
| Mở ZIP 20.000 mục, lần đầu | **266 ms** (184–291) | 1.703 ms (1.350–1.851) | App nhanh gấp 6,4 lần |
| Mở lại ZIP đó | 264 ms (198–292) | **184 ms** (168–205) | File Explorer nhanh hơn |
| RAM khi đang mở 100.000 file (đo 1 lần) | 194 MB, 10 tiến trình | **162 MB**, 1 tiến trình | File Explorer nhẹ hơn |

Tóm lại: app hơn rõ ở thư mục lớn, tìm kiếm và ZIP. Với thư mục nhỏ, hai bên gần như nhau. File Explorer tốn ít RAM hơn.

**Cách đo**

- Máy: i7-13700, RAM 32 GB, SSD NVMe, Windows 11 Pro bản 26300. Đo ngày 29/12/2026, Windows Defender vẫn bật.
- Script chụp cửa sổ liên tục từ bên ngoài, khoảng 27 ms một hình, và lấy lúc danh sách đã hiện đủ. Hai app được đo cùng một cách. Chênh lệch dưới khoảng 50 ms nên coi là ngang nhau.
- Riêng ô tìm của File Explorer không chụp được, nên script hỏi danh sách của nó qua UI Automation.
- Có một vòng chạy trước để làm nóng bộ đệm đĩa, không tính vào kết quả.

**Đọc kết quả thế nào**

- Tìm kiếm: ở thư mục Windows đã lập chỉ mục, File Explorer có thể nhanh hơn nhiều. Trường hợp đó chưa đo.
- File Explorer chạy bằng `/separate` để không lẫn với taskbar và các cửa sổ khác. RAM của nó thay đổi nhiều giữa các lượt đo.
- File mẫu là file văn bản nhỏ. Chưa so ảnh thu nhỏ, sao chép, ổ mạng, hay máy yếu hơn.

Đo lại trên máy bạn: build bản release như mục [Tự build](#tự-build), đóng app nếu đang mở, rồi chạy lệnh dưới. Mất khoảng 6 phút, có mở và đóng vài cửa sổ.

```powershell
node scripts/bench-explorer.mjs
```

## Tính năng

| Nhóm | Có gì |
|---|---|
| Điều hướng | Tab (kéo đổi chỗ, tách thành cửa sổ, mở lại tab vừa đóng), hai khung cạnh nhau, cột lồng nhau, ghim thư mục, cây thư mục, thanh địa chỉ có gợi ý và hiểu `%APPDATA%`, `shell:` |
| Danh sách | 8 kiểu xem, ảnh thu nhỏ, sắp theo mọi cột, nhóm theo tên, ngày, loại hoặc dung lượng, dung lượng thư mục ngay trong danh sách, tự cập nhật khi app khác đổi file |
| Tìm kiếm | Tìm trong mọi thư mục con, không cần gõ dấu; lọc theo đuôi, dung lượng, ngày; câu thường như "ảnh tuần trước"; tìm trong nội dung file và chữ trong ảnh, PDF; đọc trước thư mục đã chọn khi máy rảnh |
| Bản đồ dung lượng | Thấy ngay thư mục nào chiếm chỗ, rồi xóa hoặc chuyển ngay tại đó; báo thư mục nào vừa phình ra so với lần quét trước |
| Thao tác file | Hoàn tác và làm lại, gợi ý thư mục hay chuyển tới, đổi tên hàng loạt có xem trước (tìm/thay, regex, số thứ tự, ngày), luật tự sắp xếp thư mục (chuyển sau khi bạn duyệt), gợi ý luật từ thói quen chuyển file, gợi ý tên file theo nội dung, hàng đợi sao chép có Tạm dừng, giá tạm để gom file từ nhiều nơi |
| Dọn dẹp | Giải phóng dung lượng ổ đĩa (file tạm, ảnh thu nhỏ, bộ đệm, Thùng rác), tìm file trùng và ảnh gần giống, gom các phiên bản của một tài liệu và so phần chữ, đề xuất dọn thư mục, tổng kết Tải xuống (bộ cài đã dùng, file trùng, bản cũ, file lâu không dùng), so sánh hai thư mục. Chỉ thay đổi file khi bạn chọn và bấm xác nhận |
| File nén | Duyệt trong ZIP như thư mục, thả file vào ZIP, ZIP có mật khẩu; giải nén RAR, 7z, TAR |
| Xem trước | Phím Space để xem nhanh; khung chi tiết cho biết file tải về từ trang nào; ảnh, video, âm thanh, PDF, mã nguồn có tô màu, Markdown, CSV dạng bảng, JSON dạng cây, font, ảnh HEIC, TIFF và Photoshop, ebook EPUB, mô hình 3D, SQLite, email; phần chữ của Word, Excel, PowerPoint; mã băm MD5, SHA-256 |
| Nâng cao | Bảng lệnh, tự đổi phím tắt, lệnh tự đặt, trạng thái Git, nhãn màu, đổi định dạng ảnh hàng loạt, mở Terminal tại chỗ |
| Giao diện | 12 theme có sẵn (6 sáng, 6 tối), tự theo Windows, hoặc tự viết theme; 88 ngôn ngữ, mặc định theo Windows |
| Hệ thống | Menu chuột phải có lệnh của app khác, Thùng rác, ổ mạng, FTP, WSL, trạng thái OneDrive, đặt làm mặc định cho thư mục và Win E |

### Cú pháp tìm

| Gõ | Nghĩa |
|---|---|
| `ke hoach` | Tên có cả hai chữ, không cần gõ dấu |
| `ext:docx;pdf` | Theo đuôi file |
| `size:>10mb` | Lớn hơn 10 MB |
| `dm:7days` | Sửa trong 7 ngày gần đây |
| `"bao cao" !nhap` | Có đúng cụm này, không có chữ "nhap" |
| `*.jpg \| *.png` | Khớp một trong hai mẫu |

## Cài đặt

Tải file `setup.exe` ở trang [Releases](https://github.com/nguoimegame/savvy-folder/releases) rồi bấm đúp. Cần Windows 11, không cần quyền quản trị.

File chưa được ký số, nên Windows SmartScreen có thể cảnh báo: bấm **More info > Run anyway**. Mỗi bản phát hành ghi mã SHA-256 để bạn đối chiếu.

- **Đặt làm mặc định:** bật trong Cài đặt của app. Ở đó cũng có nút trả lại File Explorer.
- **Gỡ:** Cài đặt Windows > Ứng dụng. Cài bằng zip thì chạy `uninstall.ps1` trong thư mục đã cài.

### Tự build

Máy cần:

- Windows 11, có WebView2 (Windows 11 cài sẵn).
- [Rust](https://rustup.rs) bản stable mới, kèm Visual Studio Build Tools (C++).
- [Node.js](https://nodejs.org) 24.

Chạy từ thư mục gốc của repo, trong PowerShell:

```powershell
npm --prefix ui ci
```

```powershell
npm --prefix ui run build
```

```powershell
cargo build --release --workspace
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
```

Lệnh cuối tạo file cài `target\package\SavvyFolder-<bản>-setup.exe`, bấm đúp để cài. Lần đầu nó tải NSIS (2,4 MB) vào `target\tools`. Không muốn tải thì bỏ qua lệnh này: giải nén `target\package\SavvyFolder.zip` do lệnh trước tạo rồi chạy `install.ps1`. App được cài vào `%LOCALAPPDATA%\Programs\SavvyFolder`, không cần quyền quản trị.

Chạy thử, không cài: mở `target\release\savvyfolder.exe`. Giữ `sfe-shell-host.exe` nằm cạnh, vì menu chuột phải và ảnh thu nhỏ cần nó.

## Phím tắt

| Phím | Việc |
|---|---|
| `Ctrl K` | Tìm trong thư mục con |
| `Ctrl F` | Lọc thư mục đang xem |
| `Ctrl L` | Gõ đường dẫn |
| `Ctrl Shift P` | Bảng lệnh: gõ tên để chạy lệnh |
| `Space` | Xem nhanh |
| `Ctrl T`, `Ctrl W`, `Ctrl Shift T` | Mở tab, đóng tab, mở lại tab vừa đóng |
| `Ctrl Shift D` | Hai khung cạnh nhau |
| `Ctrl Z`, `Ctrl Y` | Hoàn tác, làm lại |
| `Ctrl Shift V` | Dán vào hàng đợi sao chép |
| `Ctrl Shift C` | Chép đường dẫn |
| `Ctrl Shift 1` đến `9` (trừ `4`) | Đổi kiểu xem |

Phần lớn phím của các lệnh chung đổi được trong Cài đặt, mục Phím tắt.

## Riêng tư và an toàn

- **Không tự gửi gì ra ngoài.** Phần giao diện bị cắt mạng. Tìm theo nghĩa và tóm tắt bằng AI tắt sẵn; bật lên thì app chỉ gọi model chạy trên chính máy bạn (LM Studio, Ollama).
- **Xóa thường thì vào Thùng rác** và hoàn tác được. `Shift Delete` và "Giải phóng dung lượng" xóa hẳn.
- **Lệnh của app khác chạy ở tiến trình riêng.** Một tiện ích chuột phải bị treo thì app vẫn dùng được.
- **Trình xem file bên thứ ba bị cách ly:** không vào được mạng, chỉ đọc file đang xem.

Cài đặt, theme và trình xem tự thêm nằm ở `%APPDATA%\SavvyFolder`.

## Mở rộng

| Muốn | Đọc |
|---|---|
| Đổi màu app bằng một file JSON | [Viết theme](docs/extending/theme.md) |
| Xem thêm loại file | [Viết trình xem](docs/extending/viewer.md) |
| Cho AI đọc file qua MCP | [Dùng với AI](docs/extending/ai.md) |

Quyền AI tắt sẵn. Khi bật, AI chỉ đọc được trong những thư mục bạn chọn, không sửa hay xóa được gì. Nếu AI chạy trên đám mây thì tên và nội dung file nó đọc sẽ rời khỏi máy.

## Phát triển

```
ui (React) ──IPC──> src-tauri (app) ──> crates/shell ──> crates/core
                                        crates/cli (sfe, MCP) ──┘
```

| Thư mục | Giữ gì |
|---|---|
| `crates/core` | Liệt kê, tìm kiếm, bản đồ, nhật ký hoàn tác, cài đặt |
| `crates/shell` | Mọi việc với Windows Shell, và tiến trình phụ `sfe-shell-host.exe` |
| `src-tauri` | Nối giao diện với hai phần trên |
| `ui` | Giao diện React |
| `crates/cli` | `sfe.exe`: máy chủ MCP, kiểm tra theme và trình xem |

Chạy bản dev, sửa giao diện là thấy ngay:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/dev.ps1
```

Chạy test (build giao diện trước, vì app nhúng `ui/dist` lúc biên dịch):

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

Muốn gửi thay đổi thì đọc [CONTRIBUTING.md](CONTRIBUTING.md). Đọc thêm: [kiến trúc](docs/architecture.md), [danh sách tính năng](docs/feature-tracking.md), [số đo hiệu năng](docs/gates/performance.md).

## Giới hạn đã biết

- Giao diện mặc định theo ngôn ngữ Windows, đổi ở Cài đặt > Giao diện. Trừ tiếng Việt và tiếng Anh, bản dịch do máy làm và chưa có người bản ngữ đọc lại; sửa ở `ui/src/i18n/locales/<mã>.json`. Câu tìm kiếm tự nhiên chỉ hiểu tiếng Việt.
- Chưa thay hộp thoại Open/Save, desktop và taskbar của Windows. Việc này nằm ngoài mục tiêu.
- Điện thoại, máy ảnh cắm USB (MTP) hiện ở cột trái: mở, chép về Tải xuống, dán file vào. Chưa xóa hay đổi tên trên thiết bị.
- Cắt file trong ZIP: mục chỉ rời khỏi ZIP khi dán trong app (không hoàn tác được); dán ở app khác thì ZIP giữ nguyên. RAR có mật khẩu cần máy đã cài 7-Zip hoặc WinRAR; mật khẩu RAR có dấu có thể không nhận.
- SFTP (`sftp://tên@máy/thư-mục` ở trang Mạng) chỉ đăng nhập bằng khóa SSH; chưa xóa hay đổi tên trên máy chủ. Thư mục Dropbox, Google Drive, iCloud Drive hiện ở cột trái nếu có.
- Chép lên FTP: sao chép file, mở máy chủ ở trang Mạng rồi bấm "Dán vào đây". Chưa có thanh tiến độ và nút Hủy; thư mục rỗng không được tạo.
- Nhãn màu theo file khi đổi tên hay chuyển trong cùng ổ NTFS; chuyển sang ổ khác thì mất nhãn.

## Giấy phép

Copyright (C) 2026 nguoimegame

Phát hành theo [GNU GPL phiên bản 3](LICENSE) (`GPL-3.0-only`). Bạn được dùng, sửa và chia sẻ; nếu phát hành app hay bản sửa thì phải kèm mã nguồn theo cùng giấy phép. App không có bảo hành.

Thư viện chép sẵn trong repo liệt kê ở [extensions/THIRD-PARTY.md](extensions/THIRD-PARTY.md). Gói cài kèm `THIRD-PARTY-LICENSES.txt`: giấy phép của các thư viện app dùng, do `scripts/licenses.mjs` tự gom mỗi lần đóng gói.
