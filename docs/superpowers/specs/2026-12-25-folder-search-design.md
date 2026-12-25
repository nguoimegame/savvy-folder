# Tìm file trong thư mục đang mở: bản thiết kế

Ngày 25/12/2026. Trạng thái: **đã duyệt**. Bổ sung cho `2026-12-25-smart-file-explorer-design.md`, `2026-12-25-browse-ui-design.md` và `2026-12-25-space-map-design.md`.
Tham khảo: Everything, https://www.voidtools.com/support/everything/

**Bạn đã chọn:** tìm giống Everything, mở tìm kiếm ở thư mục nào thì chỉ tìm trong thư mục đó, và đọc thư mục khi mở tìm kiếm (cách 1, không cần quyền quản trị). Mục ghi *(đề xuất)* là do Claude chọn.

## Mục đích
Gõ vài chữ là thấy ngay file khớp tên ở mọi cấp bên dưới thư mục đang mở, khỏi phải nhớ file nằm ở thư mục con nào *(đề xuất, suy từ yêu cầu)*.

## Không làm
- Tìm cả máy, dịch vụ Windows, đọc bảng file NTFS, lưu chỉ mục xuống đĩa.
- Tìm trong nội dung file, tìm theo nghĩa, regex, nhóm điều kiện bằng `< >`, lưu câu tìm.
- Đổi cách AI tìm file: AI vẫn chỉ tìm trong các thư mục bạn đã cho phép.

**Coi là thất bại nếu**
- Mở app hoặc duyệt ở Danh sách bị chậm đi vì tìm kiếm.
- Một lệnh trong menu chạy nhầm sang file khác với file đang chọn.
- Kết quả thiếu hoặc cũ mà app không báo.

## Các hướng đã cân nhắc
| Hướng | Được | Mất |
|---|---|---|
| **Đọc thư mục khi mở tìm kiếm (đã chọn)** | Không cần quyền quản trị; dùng lại bộ quét của Bản đồ; chạy được cả trên ổ mạng và USB | Thư mục rất lớn phải chờ vài chục giây mới đủ kết quả |
| Đọc bảng file NTFS và nhật ký USN như Everything | Gốc ổ có đủ kết quả nhanh hơn | Cần quyền quản trị; phải đọc bảng của cả ổ dù chỉ tìm một thư mục |

Đo trên máy này bằng chương trình thử, 8 luồng, một phần đã có trong cache: Tải xuống 63.268 mục trong 1,8 giây; `D:\WorkSpace` 1.963.484 mục trong 13,5 giây.

## Giao diện
```
[←][→][↑] D: › WorkSpace   [Tìm trong WorkSpace: ke hoach ext:docx   ×]
Đang đọc… 804.771 mục, 12 kết quả   [Dừng]
Tên                  Thư mục        Sửa lần cuối   Loại   Dung lượng
Kế hoạch 2026.docx   Docs\Quý 1     20/12/2026     Word        48 KB
```
- **Mở:** Ctrl K hoặc nút **Tìm** cạnh ô lọc. Ô tìm thay chỗ ô lọc. Ctrl F ở Danh sách vẫn chỉ lọc các mục nằm ngay trong thư mục; khi đang tìm thì đưa con trỏ về ô tìm.
- **Đóng:** Esc, nút ×, hoặc đi sang thư mục khác. Esc khi Cài đặt đang mở thì đóng Cài đặt trước.
- **Ô trống:** chưa hiện kết quả, chỉ hiện vài ví dụ cú pháp; app vẫn đọc trong lúc đó.
- **Cột Thư mục** ghi vị trí so với thư mục đang tìm. Bấm vào đó, hoặc Ctrl Enter, để mở thư mục chứa và chọn sẵn file.
- **Mở kết quả:** Enter hoặc bấm đúp. File thì mở, thư mục thì đi vào. Bấm Quay lại là về đúng câu tìm, kết quả và vị trí cuộn cũ.
- **Bàn phím:** mũi tên xuống từ ô tìm sang kết quả đầu tiên; còn lại như Danh sách. Enter trong ô tìm không mở gì, vì kết quả có thể vừa đổi. Khi kết quả đổi, con trỏ đi theo mục nó đang chỉ.
- **Khung chi tiết và xem trước** dùng như ở Danh sách. Cửa sổ dưới 760 px ẩn cột ngày và loại, giữ cột Thư mục.
- **Sắp xếp:** mặc định theo tên, thư mục đứng trước, bấm tiêu đề để đổi, như Danh sách.
- **File ẩn:** theo nút Hiện file ẩn. Mục nằm trong thư mục ẩn cũng tính là ẩn. Khi có mục khớp đang bị ẩn thì ghi "và N mục ẩn" kèm nút Hiện.
- **Bấm Danh sách hoặc Bản đồ** thì rời tìm kiếm; Ctrl K ở Bản đồ thì tìm trong thư mục Bản đồ đang xem.

### Menu và kéo thả với nhiều mục
Phần gọi menu Windows hiện coi mọi mục đang chọn là nằm chung một thư mục. Với kết quả tìm kiếm điều đó không còn đúng: hai file trùng tên ở hai thư mục có thể làm lệnh Xóa chạy nhầm file.
- Các mục cùng một thư mục: menu như bình thường.
- Khác thư mục: không mở menu, ghi "Các mục đang chọn nằm ở nhiều thư mục. Chọn các mục trong cùng một thư mục để dùng menu." Tiến trình phụ mở menu cũng phải tự từ chối, không chỉ dựa vào giao diện.
- Kéo sang app khác chỉ sao chép. Phải thử với hai file trùng tên ở hai thư mục; nếu không đúng thì cũng từ chối như menu.

## Cú pháp
| Viết | Nghĩa |
|---|---|
| `ke hoach` | Tên có cả "ke" và "hoach". Không phân biệt hoa thường và dấu |
| `"ke hoach"` | Có đúng cụm này |
| `.doc \| .pdf` | Một trong hai |
| `!nhap` | Không có "nhap" |
| `*.jpg` `anh?.png` | Mẫu, phải khớp cả tên |
| `docs\ke` | Có `\` thì so với đường dẫn tính từ thư mục đang tìm |
| `ext:docx;pdf` | Đuôi file |
| `size:>10mb` `size:1mb..5mb` | Dung lượng (b, kb, mb, gb, tb; 1 kb = 1024 byte). Thư mục không bao giờ khớp |
| `dm:today` `dm:yesterday` `dm:7days` `dm:2026-12` `dm:>2026-01-15` | Ngày sửa theo giờ máy; `7days` là 7 ngày gần đây |
| `file:` `folder:` | Chỉ file, chỉ thư mục |

- `|` ghép hai điều kiện đứng sát nó trước, rồi mới tới dấu cách: `bao cao .doc | .pdf` là có "bao", có "cao", và đuôi một trong hai *(đề xuất)*.
- `size:` và `dm:` nhận `>`, `>=`, `<`, `<=` và khoảng `a..b`; `!` đứng trước điều kiện nào cũng được.
- Đang gõ dở (`size:`, `size:>`) thì bỏ qua điều kiện đó, không báo lỗi. Ngoặc kép chưa đóng thì tính tới hết câu. Viết sai (`size:abc`, `abc:1`, `size:5mb` thiếu dấu so sánh) thì báo ngay dưới ô và giữ kết quả đang có.
- `dm:>7days` là cũ hơn 7 ngày, `dm:<7days` là trong 7 ngày gần đây.
- Ô lọc của Bản đồ giữ cú pháp riêng kiểu SpaceSniffer, vì đã duyệt như vậy.

## Khi nào đọc ổ đĩa
| Lúc | App làm gì |
|---|---|
| Mở app, duyệt ở Danh sách | Không đọc, không theo dõi |
| Mở tìm kiếm | Đọc thư mục đang mở và mọi cấp bên dưới, kết quả hiện dần |
| Tìm ở thư mục con của vùng đã đọc | Dùng lại, chỉ hiện kết quả trong thư mục con đó |
| Tìm ở nơi khác | Dừng lần đọc cũ, đọc thư mục mới |
| Bấm **Dừng** | Giữ phần đã đọc, ghi "Đã dừng, kết quả có thể thiếu" |
| F5 | Đọc lại từ đầu, giữ câu tìm |
| Rời tìm kiếm | Ngừng đọc và ngừng theo dõi. Dữ liệu đã đọc xong giữ 5 phút rồi trả RAM; đọc dở thì bỏ |
| Quay lại trong 5 phút | Hiện ngay, kèm "Đọc lúc 10:32, F5 để đọc lại" |

Khi đang tìm, app theo dõi thư mục và tự cập nhật kết quả, giữ các mục đang chọn nếu chúng còn. Thay đổi quá dồn dập hoặc ổ không hỗ trợ thì ghi "Có thể đã cũ, F5 để đọc lại".

Bản đồ và tìm kiếm **dùng chung một cây**, mỗi lúc tối đa một cây trong RAM: mở Bản đồ rồi tìm cùng thư mục thì không đọc lại.

### Các trường hợp riêng
- Junction và symlink có trong kết quả nhưng không đi vào bên trong.
- File chỉ có trên đám mây vẫn tìm được, hiện dung lượng thật và không bị tải về.
- Thư mục không có quyền đọc: bỏ qua, ghi số lượng ở dòng trạng thái.
- Tên dễ nhầm (kết thúc bằng dấu chấm, trùng tên thiết bị): vẫn tìm được; menu và mở file từ chối như hiện nay.
- Thư mục đang tìm bị xóa hoặc ổ bị rút: báo lỗi, còn nút Thử lại và Lên thư mục cha.

## Thuật toán
Lấy các ý chính của Everything, trừ phần đọc NTFS:
1. **Tên nằm liền nhau trong RAM.** Tên đã bỏ dấu và chữ thường nằm trong một bộ đệm liên tục, tính một lần lúc đọc. Mỗi lần tìm là quét bộ đệm này, chia cho nhiều lõi.
2. **Điều kiện rẻ chạy trước:** loại, dung lượng, ngày, rồi tới tên, cuối cùng là đường dẫn.
3. **Gõ thêm chữ thì lọc tiếp kết quả cũ,** chỉ khi câu mới chắc chắn hẹp hơn. Đổi `!`, `|`, mẫu hoặc điều kiện số thì tìm lại từ đầu.
4. **Thứ tự sắp xếp tính sẵn** sau khi đọc xong, nên câu khớp hàng triệu mục không phải sắp xếp lại. Trong lúc còn đọc thì chỉ sắp xếp các mục khớp.
5. **Không lưu đường dẫn.** Mỗi mục chỉ nhớ thư mục cha; đường dẫn ghép khi hiện dòng hoặc khi câu tìm có `\`.
6. **Gõ tiếp thì bỏ lần tìm cũ;** kết quả cũ không được đè lên kết quả mới.

Rust giữ toàn bộ dữ liệu; React chỉ xin từng đoạn đang nhìn thấy, dùng lại bảng của Danh sách. Đọc bằng tối đa 8 luồng. Không thêm gói phụ thuộc mới.

Phần này thay cho "SQLite FTS5" ở phần **tìm tên** trong thiết kế chính. Tìm trong nội dung ở giai đoạn 3 không đổi.

## Mục tiêu
Đo trên máy này, bản release.

| Việc | Mục tiêu |
|---|---|
| Danh sách | Giữ nguyên: dòng đầu dưới 100 ms, cuộn p95 tối đa 20 ms |
| Kết quả đầu tiên khi tìm trong Tải xuống, câu khớp nhiều mục | dưới 300 ms |
| Đọc hết Tải xuống, `D:\WorkSpace` (đã trong cache) | dưới 3 giây, dưới 20 giây |
| Mỗi lần đổi câu tìm theo tên, 2 triệu mục, đã đọc xong | dưới 50 ms |
| Như trên, câu có `\` | dưới 150 ms |
| RAM thêm cho 2 triệu mục | dưới 320 MB |
| RAM rảnh 5 phút sau khi rời tìm kiếm | dưới 300 MB |

Con số 200 MB tôi nói trước đó là quá thấp: tính lại theo cấu trúc cây của Bản đồ, cộng tên đã bỏ dấu và thứ tự sắp xếp, thì khoảng 250 đến 320 MB. Gốc ổ D (hơn 2,8 triệu mục) sẽ cần nhiều hơn. Chưa đo lần đọc đầu sau khi bật máy.

### Số đo ngày 25/12/2026
| Việc | Đo được |
|---|---|
| Danh sách, 100.000 file | Dòng đầu 38 ms, cuộn p95 18,4 ms |
| Kết quả đầu tiên | Tải xuống 0,13 giây; thư mục 100.000 file 216 đến 269 ms |
| Đọc hết Tải xuống (63.268 mục) | 1,0 giây lần đầu, 0,5 giây khi đã trong cache |
| Đọc hết `D:\WorkSpace` (2.121.564 mục) | 22,8 giây lần đầu, 14,0 giây khi đã trong cache |
| Đổi câu tìm, 2 triệu mục | 10 đến 28 ms; câu có `\` 45 ms |
| Từ phím tới khi thấy kết quả, 100.000 file | 16 ms |
| RAM thêm cho 2 triệu mục | 251 MB; cả app 423 MB khi tìm trong `D:\WorkSpace` |
| RAM rảnh 5 phút sau khi rời tìm kiếm | 179 MB |

Đã thử trong app thật: mở thư mục chứa, Quay lại, F5, Dừng, file thêm và xóa trong lúc tìm, file ẩn, junction, hai file trùng tên ở hai thư mục (menu bị từ chối), chuyển nhanh giữa Bản đồ và tìm kiếm, theme sáng và tối, cửa sổ hẹp. OneDrive: 14.290 file chỉ có trên mây vẫn ở trên mây sau khi tìm.

Chưa thử: gõ bằng bộ gõ tiếng Việt thật, kéo hai file trùng tên vào File Explorer bằng chuột thật, lần đọc đầu sau khi bật máy.

## Kiểm tra
- **Tự động:** từng dòng cú pháp và lỗi của nó; lọc tiếp cho cùng kết quả như tìm lại từ đầu; sự kiện của lần đọc cũ không hiện lên; file thêm, xóa, đổi tên trong lúc tìm; file ẩn; tên lạ.
- **An toàn:** chọn hai file trùng tên ở hai thư mục, menu phải bị từ chối ở cả giao diện lẫn tiến trình phụ.
- **Tốc độ:** thêm bài đo 2 triệu mục, chạy riêng như bài đo 100.000 file.
- **Trong app thật:** tìm, mở, mở thư mục chứa, Quay lại, F5, Dừng, menu và kéo thả.

## Thứ tự làm
Bắt đầu sau khi nhánh `feat/space-map` làm xong và được gộp, vì cả hai sửa chung cây, bộ quét, thanh trên và màn chính. Khi đó cây của Bản đồ cần nhớ thêm: file ẩn, liên kết, file chỉ có trên đám mây. Số của Bản đồ không được đổi vì việc này.

## Để người làm tự quyết
Cấu trúc bộ đệm tên, cách chia việc giữa các luồng, cách gộp lệnh tìm kiếm với lệnh của Danh sách, cách nhớ kết quả cho nút Quay lại.
