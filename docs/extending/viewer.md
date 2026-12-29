# Viết trình xem file cho SavvyFolder

Một trình xem là một thư mục gồm `manifest.json` và một trang HTML. App chạy trang đó trong khung cách ly ở cạnh danh sách file khi người dùng chọn một file có đuôi mà trình xem khai báo.

## Cài đặt

Đặt thư mục vào `%APPDATA%\SavvyFolder\extensions\<id>\`, rồi **khởi động lại app**.

```
extensions\
  csv-bang\
    manifest.json
    index.html
    main.js
```

Trình xem của người dùng thắng trình xem có sẵn cho cùng đuôi file. Trình xem không nạp được thì **Cài đặt** liệt kê lý do.

## manifest.json

Schema: `manifest.schema.json`.

| Trường | Ý nghĩa |
|---|---|
| `api` | Luôn là `1` |
| `id` | 2 đến 40 ký tự `a-z`, `0-9`, `-`. Phải trùng tên thư mục, và khác mã có sẵn: `text`, `image` và các mã `savvy-*` trong thư mục `extensions` của app |
| `name` | Tên hiển thị |
| `version` | Ví dụ `"1.0.0"` |
| `entry` | File HTML trong thư mục |
| `extensions` | Đuôi file, viết thường, không có dấu chấm |
| `maxBytes` | Số byte đầu của file mà trình xem được đọc, từ 1 đến 536870912 |

## Thư viện `/_sdk/sfe-viewer.js`

```js
import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(file, ctx) {},   // bắt buộc: vẽ file
  theme(theme) {},            // không bắt buộc: gọi sau open(), mỗi khi màu đổi
});
```

- `file`: `{ name, ext, size }`.
- `ctx.text()`: nội dung dạng chữ. Đọc được UTF-8, UTF-16 có BOM, còn lại coi là windows-1258.
- `ctx.readAll()`: `Uint8Array` của cả file, hoặc `maxBytes` đầu nếu file lớn hơn.
- `ctx.read(offset, len)`: một đoạn, trong phạm vi `maxBytes`.
- `ctx.theme` và tham số của `theme()`: `{ appearance: "light" | "dark", tokens: { ink: "#1a2023", ... } }`. `theme()` không bao giờ chạy trước khi `open()` xong.
- `ctx.lang`: mã ngôn ngữ giao diện app đang dùng, ví dụ `"vi"`, `"en"`, `"pt-BR"`, `"sr-Latn"`. Danh sách còn dài thêm, nên luôn chuẩn bị chữ dự phòng: `words[ctx.lang] ?? words.en`.

Khi `open` chạy xong, khung được coi là đã hiện. Nếu `open` ném lỗi, app hiện thông báo của lỗi đó. Sau **5 giây** chạy mà chưa xong, app gỡ khung và báo "Trình xem không phản hồi". Thời gian chờ app đọc file (`ctx.read`) không tính.

Màu của theme có sẵn dưới dạng biến CSS `--sfe-<token>`, ví dụ `var(--sfe-ink)`, `var(--sfe-line)`, `var(--sfe-mute)`. Nền khung trong suốt.

## Giới hạn cách ly

- **Không có mạng.** Không `fetch`, không tải ảnh, font hay script từ ngoài.
- **Không có script viết thẳng trong HTML.** Đặt code vào file `.js` và nạp bằng `<script type="module" src="main.js">`. Thẻ `<style>` thì được.
- Không gọi được lệnh của app, không đọc được trang của app, không có `localStorage`, không mở cửa sổ mới.
- Chỉ đọc được file đang mở. Không có cách chỉ định file khác.
- Ảnh: dùng `blob:` hoặc `data:`.
- Hiện nội dung file bằng `textContent`, đừng ghép vào `innerHTML`.
- Thư viện bên ngoài (đọc PDF, Excel...) phải chép vào trong thư mục extension.
- WebAssembly dùng được, nhưng `fetch` bị chặn nên không nạp được file `.wasm`: nhúng byte của nó vào một module `.js` (ví dụ chuỗi base64) rồi gọi `WebAssembly.instantiate(bytes)`.

## Ví dụ đầy đủ: xem CSV thành bảng

App đã có sẵn trình xem CSV; ví dụ này ngắn hơn để dễ đọc, và khi cài thì được dùng thay bản có sẵn.

`manifest.json`

```json
{
  "api": 1,
  "id": "csv-bang",
  "name": "Bảng CSV",
  "version": "1.0.0",
  "entry": "index.html",
  "extensions": ["csv"],
  "maxBytes": 1048576
}
```

`index.html`

```html
<!doctype html>
<meta charset="utf-8" />
<style>
  body { margin: 0; color: var(--sfe-ink); font: 12px/1.5 "Segoe UI", sans-serif; }
  table { border-collapse: collapse; }
  th, td { border: 1px solid var(--sfe-line); padding: 2px 8px; text-align: left; white-space: nowrap; }
  th { color: var(--sfe-mute); }
</style>
<table></table>
<script type="module" src="main.js"></script>
```

`main.js`

```js
import { sfeViewer } from "/_sdk/sfe-viewer.js";

// Đọc CSV, kể cả ô nằm trong dấu nháy kép có dấu phẩy hoặc xuống dòng.
function parse(text) {
  const rows = [[]];
  let cell = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') cell += text[i++];
      else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") {
      rows.at(-1).push(cell);
      cell = "";
    } else if (c === "\n") {
      rows.at(-1).push(cell);
      cell = "";
      rows.push([]);
    } else if (c !== "\r") cell += c;
  }
  if (cell || rows.at(-1).length) rows.at(-1).push(cell);
  else rows.pop();
  return rows;
}

sfeViewer({
  async open(_file, ctx) {
    const table = document.querySelector("table");
    // Chỉ vẽ 500 dòng đầu để khung hiện nhanh.
    for (const [index, cells] of parse(await ctx.text()).slice(0, 500).entries()) {
      const row = table.insertRow();
      for (const value of cells) {
        const cell = row.appendChild(document.createElement(index === 0 ? "th" : "td"));
        cell.textContent = value;
      }
    }
  },
});
```

## Kiểm tra

```
sfe ext check <thư mục> [--json]
```

Mã thoát 0 khi hợp lệ, 1 khi có lỗi. Với `--json`: `{ "ok": false, "issues": [{ "path": "id", "message": "..." }] }`.

## Extension đề xuất lệnh

`manifest.json` khai báo được `commands`. Extension chỉ có lệnh thì bỏ `entry`, `extensions`, `maxBytes`.

```json
{
  "api": 1,
  "id": "cong-cu",
  "name": "Công cụ",
  "version": "1.0.0",
  "commands": [{ "name": "Mở bằng Notepad", "program": "notepad.exe", "args": "{path}" }]
}
```

App **không tự chạy** lệnh nào của extension. Chúng hiện ở Cài đặt > Lệnh tự đặt cùng chương trình và tham số; người dùng bấm "Thêm" thì mới thành lệnh của mình. `{path}`, `{paths}`, `{dir}` như lệnh tự đặt.
