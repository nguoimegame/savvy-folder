# Viết theme cho SavvyFolder

Theme là một file JSON gồm 18 màu. Không có CSS, không có ảnh, không có font. Hình nét ở dải tab chỉ riêng cho theme có sẵn; theme bạn viết dùng hình đường cong, tô bằng màu `acc`.

App có sẵn 12 theme trong thư mục `themes/` của repo; chép một file ra rồi đổi `id`, `name` và màu là cách bắt đầu nhanh nhất.

## Cài đặt

Đặt file `.json` vào `%APPDATA%\SavvyFolder\themes\`. Quay lại cửa sổ app là thấy theme trong **Cài đặt → Giao diện**. Sửa file đang dùng rồi quay lại app, màu đổi ngay. File hỏng thì app giữ màu hiện tại và ghi lý do trong Cài đặt.

## Định dạng

Schema: `theme.schema.json`. Ví dụ đầy đủ:

```json
{
  "id": "nau",
  "name": "Nâu",
  "appearance": "dark",
  "tokens": {
    "bg": "#1b1512",
    "panel": "#241c18",
    "surface": "#2a211c",
    "ink": "#f0e9e4",
    "mute": "#b8aaa0",
    "line": "#40342c",
    "hover": "#362b24",
    "sel": "#55402f",
    "acc": "#e0a96d",
    "onacc": "#2a1a0c",
    "folder": "#e3ae4c",
    "doc": "#7fb0f2",
    "img": "#cb9be4",
    "vid": "#f09078",
    "sheet": "#7cc992",
    "app": "#a3aeb0",
    "mark": "#5d4a12",
    "shadow": "#00000080"
  }
}
```

- `id`: chữ không dấu, số, `-`, `_`. Không được là `system`, `light`, `dark`, mã của các theme có sẵn khác (`savvy-paper`, `savvy-sea`, `savvy-blossom`, `savvy-midnight`, `savvy-charcoal`, `savvy-violet`, `savvy-spring`, `savvy-summer`, `savvy-autumn`, `savvy-winter`) hay trùng theme bạn đã cài.
- `appearance`: `light` hoặc `dark`; quyết định màu của thanh cuộn và ô nhập.
- Màu: `#rrggbb` hoặc `#rrggbbaa`. Đủ 18 token, không thừa token nào.

## Ý nghĩa 18 token

| Token | Dùng cho |
|---|---|
| `bg` | Nền cửa sổ |
| `panel` | Thanh đường dẫn, khung bên phải, thanh trạng thái, bảng Cài đặt |
| `surface` | Nền danh sách file và ô nhập |
| `ink` | Chữ chính |
| `mute` | Chữ phụ: ngày, loại file, gợi ý |
| `line` | Đường kẻ và viền |
| `hover` | Dòng đang trỏ chuột, ô chờ tải |
| `sel` | Dòng đang chọn |
| `acc` | Nút chính, viền focus |
| `onacc` | Chữ trên nền `acc` |
| `folder` | Biểu tượng thư mục |
| `vid` | File video; hiện cũng là màu cảnh báo |
| `shadow` | Bóng đổ của bảng nổi |
| `doc`, `img`, `sheet`, `app`, `mark` | Dành cho biểu tượng loại file và tô sáng kết quả tìm, sẽ dùng ở các bản sau |

## Tương phản

Các cặp chữ/nền sau phải đạt tương phản ít nhất **4,5** (WCAG AA): `ink`/`surface`, `ink`/`panel`, `ink`/`sel`, `mute`/`surface`, `mute`/`panel`, `onacc`/`acc`. Màu trong suốt được trộn lên nền trước khi tính.

## Kiểm tra

```
sfe theme check <file.json> [--json]
```

Mã thoát 0 khi hợp lệ, 1 khi có lỗi; mọi lỗi được liệt kê một lần. Lệnh này bắt được việc dùng `id` của theme có sẵn, nhưng không biết các theme khác bạn đã cài.
