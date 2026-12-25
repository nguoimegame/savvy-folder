# Smart File Explorer: bản thiết kế

Ngày 25/12/2026. Trạng thái: **đã duyệt**, bổ sung mục 8 theo yêu cầu mới (theme, extension xem file, AI).
Mockup bấm được: https://claude.ai/artifact/X6nc6jzngHqrrNthCbKMwY

Mục nào ghi *(đề xuất)* là do Claude chọn, chưa được xác nhận.

## 1. Mục đích

Một ứng dụng duyệt file cho Windows 11, làm được những việc hằng ngày của File Explorer, thêm các tính năng thông minh, và có giao diện tốt hơn rõ rệt.

**Bạn đã quyết định:** đủ tính năng của File Explorer, có tính năng thông minh, dùng Tauri (Rust + React), ưu tiên cải thiện giao diện.

**Chưa rõ:** điều gì ở File Explorer làm bạn khó chịu nhất. Bản này giả định đó là tìm file chậm, lệnh bị giấu và thư mục Tải xuống bừa bộn *(đề xuất)*.

## 2. Phạm vi

**Mục tiêu**
- Dùng thay cửa sổ File Explorer cho việc hằng ngày.
- Tìm được file khi chỉ nhớ nội dung, không nhớ tên.
- Dọn thư mục bừa bộn mà không sợ mất file.

**Không làm** *(đề xuất)*
- Thay desktop, taskbar hoặc hộp thoại Open/Save của Windows.
- Đồng bộ đám mây riêng, bản macOS hoặc Linux.
- Khung chat AI. Tính năng thông minh nằm ngay trong ô tìm, khung chi tiết và màn dọn dẹp.

**Coi là thất bại nếu**
- App tự di chuyển, đổi tên hoặc xóa file khi chưa được đồng ý.
- Nội dung file rời khỏi máy khi người dùng chưa bật.
- Duyệt file chậm hơn File Explorer thấy rõ.

## 3. Các hướng đã cân nhắc

| Hướng | Được | Mất |
|---|---|---|
| **Tauri (Rust + React), đã chọn** | Làm giao diện nhanh và linh hoạt nhất | Menu chuột phải và kéo thả native tốn công; thêm RAM cho WebView2 |
| C# + WinUI 3 | Hợp Windows nhất | Tùy biến giao diện chậm hơn |
| C# + WPF | Ổn định, chín muồi | Phải tự làm giao diện kiểu Win 11 |

## 4. Giao diện

### Khác gì File Explorer

| File Explorer | App này |
|---|---|
| Ô địa chỉ và ô tìm tách rời | Một thanh duy nhất: đường dẫn, tìm file, hỏi bằng câu thường, gõ lệnh (Ctrl K) |
| Hàng icon không chữ, luôn hiện dù không dùng được | Lệnh có chữ, đổi theo thứ đang chọn |
| Menu chuột phải hai tầng, "Show more options" | Một tầng, có phím tắt; lệnh của app khác nằm nhóm cuối |
| Cột dung lượng bỏ trống với thư mục | Có dung lượng thư mục, kèm vạch so sánh |
| Hộp thoại chép file nằm riêng | Tiến độ nằm ở thanh trạng thái, có Tạm dừng |
| Hoàn tác khó thấy | Nút Hoàn tác hiện ngay sau mỗi thao tác |

### Bố cục
Từ trên xuống: tab, thanh địa chỉ, rồi ba cột (vị trí 216 px, danh sách, chi tiết 304 px), cuối cùng là thanh trạng thái. Cửa sổ dưới 1080 px ẩn khung chi tiết; dưới 760 px ẩn thêm thanh bên và cột phụ.

### Bốn màn trong mockup
1. **Duyệt file:** bảng sắp xếp được, chọn nhiều, đổi tên tại chỗ, xem trước, tóm tắt, file liên quan.
2. **Tìm bằng câu thường:** app hiện cách nó hiểu câu hỏi thành từng điều kiện bỏ được. Mỗi kết quả có đoạn trích giải thích vì sao khớp.
3. **Duyệt đề xuất dọn dẹp:** mỗi dòng ghi từ đâu thành gì, có ô chọn. Không có gì thay đổi trước khi bấm Áp dụng.
4. **Hai khung, giao diện tối:** có lệnh "Chép sang khung phải".

### Phong cách *(đề xuất)*
- Nền trung tính hơi lạnh. Xanh lá đậm chỉ dùng cho mục đang chọn, nút chính và tiến độ. Màu vàng chỉ dành cho thư mục.
- Chữ Segoe UI Variable, cỡ 13 px. Dòng cao 37 px, có chế độ thoáng 46 px.
- Sáng hoặc tối theo Windows, đổi tay được.
- Chuyển động chỉ để báo trạng thái, khoảng 150 ms, tắt theo cài đặt Windows.
- Dùng được hết bằng bàn phím, tương phản chữ tối thiểu 4,5:1.

### Trạng thái phải có
Đang tải (hiện dần từng đợt), thư mục trống, không có kết quả, không có quyền, ổ bị rút, trùng tên khi chép, file đang được app khác dùng, chưa lập chỉ mục xong. Mockup mới vẽ hai trạng thái: thư mục trống và không có kết quả.

## 5. Kỹ thuật *(đề xuất)*

**Rust giữ dữ liệu, React chỉ vẽ.** Rust đọc, sắp xếp, lọc và giữ toàn bộ danh sách. React xin từng đoạn đang nhìn thấy và chỉ vẽ các dòng đó.

| Phần | Cách làm |
|---|---|
| Đọc thư mục | Gửi từng đợt; theo dõi thay đổi bằng `ReadDirectoryChangesW` |
| Chép, chuyển, đổi tên, xóa | `IFileOperation` của Windows; xóa luôn vào Thùng rác |
| Hoàn tác | Nhật ký thao tác riêng trong SQLite |
| Menu chuột phải | Lệnh của app khác lấy qua `IContextMenu`, chạy ở tiến trình phụ để extension lỗi không làm sập app |
| Kéo thả với app khác | OLE drag and drop, làm trong Rust |
| Thumbnail | Cache của Windows; hủy yêu cầu khi đã cuộn qua |
| Dung lượng thư mục | Tính nền, lưu cache, hiện khi có |
| Tìm tên và nội dung | SQLite FTS5 |
| Tìm theo nghĩa | Model embedding đa ngữ chạy trên máy bằng ONNX Runtime |
| Chữ trong ảnh | OCR có sẵn của Windows |
| Hiểu câu hỏi | Luật cho thời gian và loại file; phần còn lại dùng embedding |
| Tóm tắt | Model nhỏ chạy trên máy; máy yếu thì ẩn mục này |

**Lệnh của app khác trong menu:** một số extension chỉ chạy đúng trong menu native của Windows. Với các lệnh đó, app mở menu native thay vì vẽ lại.

**Riêng tư:** chỉ lập chỉ mục các thư mục người dùng chọn, mặc định là Tải xuống, Tài liệu, Màn hình và Ảnh. AI đám mây không nằm trong phiên bản đầu.

### Mục tiêu hiệu năng

| Việc | Mục tiêu |
|---|---|
| Hiện dòng đầu, thư mục đã có trong cache | dưới 100 ms |
| Cuộn 100.000 file | khoảng 60 fps |
| RAM khi rảnh, chưa tính model AI | dưới 300 MB |

Đã đo trên máy bạn: đọc thư mục 25.085 mục mất 2.059 ms lần đầu và khoảng 45 ms các lần sau. Số này đo bằng .NET, chưa phải bằng app Tauri.

## 6. Thứ tự làm

Đây là nhiều dự án nhỏ, mỗi giai đoạn có kế hoạch riêng và dùng được ngay khi xong.

1. **Kiểm chứng rủi ro:** danh sách 100.000 file, menu chuột phải có lệnh của app khác (thử bằng TortoiseGit vì máy này không cài 7-Zip), kéo thả ra app khác. Cùng giai đoạn này dựng luôn nền cho theme, extension xem file và AI. Không đạt thì xem lại lựa chọn Tauri trước khi đi tiếp.
2. **Duyệt file:** màn 1 và 4, đủ thao tác file, hoàn tác, xem trước. Chưa có AI.
3. **Tìm kiếm:** tên, nội dung, rồi tìm theo nghĩa. Màn 2.
4. **Dọn dẹp và tóm tắt:** màn 3, tóm tắt, file liên quan.

Hoãn lại *(đề xuất)*: ổ mạng nâng cao, trạng thái OneDrive, gắn thẻ, đổi tên hàng loạt theo mẫu, đặt làm trình duyệt file mặc định. Các mục này cần có trước khi gọi là đủ tính năng như File Explorer.

## 7. Để người làm tự quyết

Thư viện quản lý trạng thái và danh sách ảo trong React, cách chia module Rust, model embedding cụ thể (chọn sau khi đo với tiếng Việt), định dạng tin nhắn giữa Rust và React.

## 8. Kiến trúc mở rộng (bổ sung 25/12/2026)

**Bạn yêu cầu:** kiến trúc tối ưu, đổi được theme, thêm được extension để xem các định dạng file, AI dễ tích hợp và sử dụng. Cách làm dưới đây là *(đề xuất)*.

**Nguyên tắc:** mỗi việc chỉ có một đường đi. Giao diện, ô lệnh Ctrl K và AI đều gọi chung một danh mục hành động trong Rust, nên thêm một hành động là cả ba cùng dùng được.

| Phần | Cách làm |
|---|---|
| Lõi | Crate Rust không phụ thuộc Tauri, test được riêng |
| Theme | Một file JSON gồm 18 màu, không chứa CSS. Thả vào thư mục là dùng được; file lỗi thì giữ theme đang dùng |
| Extension xem file | Một thư mục gồm `manifest.json` và trang HTML. Chạy trong iframe cách ly: không có mạng, không gọi được lệnh của app, chỉ đọc được file đang mở |
| Trình xem có sẵn | Văn bản và ảnh, viết bằng đúng chuẩn extension trên |
| AI dùng app | `sfe mcp`: máy chủ MCP, lấy công cụ từ danh mục hành động |
| AI viết extension, theme | Tài liệu ngắn, JSON Schema, và lệnh `sfe ext check`, `sfe theme check` báo lỗi rõ để AI tự sửa |

**AI và quyền riêng tư:** AI bên ngoài có thể chạy trên đám mây, nên quyền này mặc định **tắt**. Người dùng tự bật và chọn từng thư mục. Giai đoạn 1 AI chỉ đọc. Từ giai đoạn 2, AI chỉ được *đề xuất* thay đổi; đề xuất hiện ở màn dọn dẹp và người dùng bấm Áp dụng.

**Đã cân nhắc cho extension:** nạp DLL (nhanh nhưng lỗi là sập app, đọc được mọi file), WASM (an toàn nhưng khó viết, vẫn phải tự làm phần hiển thị), iframe cách ly (chọn: an toàn, ai biết HTML hoặc dùng AI đều viết được).
