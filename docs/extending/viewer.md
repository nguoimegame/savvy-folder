# Writing a file viewer for SavvyFolder

A viewer is a folder containing `manifest.json` and an HTML page. The app runs that page in a sandbox frame next to the file list when the user selects a file with an extension declared by the viewer.

## Installation

Place the folder in `%APPDATA%\SavvyFolder\extensions\<id>\`, then **restart the app**.

```
extensions\
  csv-bang\
    manifest.json
    index.html
    main.js
```

User viewers override built-in viewers for the same file extension. If a viewer fails to load, **Settings** lists the reason.

## manifest.json

Schema: `manifest.schema.json`.

| Field | Meaning |
|---|---|
| `api` | Always `1` |
| `id` | 2 to 40 characters: `a-z`, `0-9`, `-`. Must match the folder name and differ from built-in IDs: `text`, `image`, and the `savvy-*` IDs in the app's `extensions` folder |
| `name` | Display name |
| `version` | E.g., `"1.0.0"` |
| `entry` | HTML file inside the folder |
| `extensions` | File extensions, lowercase, without leading dots |
| `maxBytes` | Leading bytes of the file the viewer is allowed to read, from 1 to 536870912 |

## The `/_sdk/sfe-viewer.js` library

```js
import { sfeViewer } from "/_sdk/sfe-viewer.js";

sfeViewer({
  async open(file, ctx) {},   // required: render the file
  theme(theme) {},            // optional: called after open(), whenever colors change
});
```

- `file`: `{ name, ext, size }`.
- `ctx.text()`: contents as text. Handles UTF-8 and UTF-16 with BOM; everything else is treated as windows-1258.
- `ctx.readAll()`: `Uint8Array` of the whole file, or the first `maxBytes` if the file is larger.
- `ctx.read(offset, len)`: a byte range within `maxBytes`.
- `ctx.theme` and the `theme()` argument: `{ appearance: "light" | "dark", tokens: { ink: "#1a2023", ... } }`. `theme()` never runs before `open()` finishes.
- `ctx.lang`: the app's current UI language code, such as `"vi"`, `"en"`, `"pt-BR"`, `"sr-Latn"`. More languages may be added, so always provide fallback text: `words[ctx.lang] ?? words.en`.

When `open` finishes, the frame is considered ready to display. If `open` throws, the app shows that error's message. If it has not finished after **5 seconds**, the app unloads the frame and shows "Viewer is not responding". Time spent waiting for the app to read the file (`ctx.read`) does not count.

Theme colors are available as `--sfe-<token>` CSS variables, such as `var(--sfe-ink)`, `var(--sfe-line)`, `var(--sfe-mute)`. The frame background is transparent.

## Sandbox restrictions

- **No network.** No `fetch`, and no loading external images, fonts, or scripts.
- **No inline scripts in HTML.** Put code in a `.js` file and load it with `<script type="module" src="main.js">`. `<style>` tags are allowed.
- Cannot call app commands, read the app's page, use `localStorage`, or open new windows.
- Can only read the currently open file. There is no way to specify another file. Compare pages read only the two compared items, see below.
- Images: use `blob:` or `data:`.
- Display file contents with `textContent`; do not interpolate into `innerHTML`.
- Third-party libraries (PDF, Excel readers, etc.) must be copied into the extension folder.
- WebAssembly works, but `fetch` is blocked so `.wasm` files cannot be loaded over fetch: embed the bytes in a `.js` module (e.g., as a base64 string) and call `WebAssembly.instantiate(bytes)`.

## Complete example: viewing CSV as a table

The app already ships with a CSV viewer; this example is shorter for readability, and once installed it replaces the built-in one.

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

// Parse CSV, including double-quoted cells containing commas or newlines.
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
    // Render only the first 500 rows so the frame appears quickly.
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

## Validation

```
sfe ext check <folder> [--json]
```

Exit code 0 when valid, 1 on error. With `--json`: `{ "ok": false, "issues": [{ "path": "id", "message": "..." }] }`.

## Command-suggesting extensions

`manifest.json` can declare `commands`. A command-only extension omits `entry`, `extensions`, and `maxBytes`.

```json
{
  "api": 1,
  "id": "cong-cu",
  "name": "Công cụ",
  "version": "1.0.0",
  "commands": [{ "name": "Mở bằng Notepad", "program": "notepad.exe", "args": "{path}" }]
}
```

The app **never runs** any extension command automatically. They appear under Settings > Custom commands along with their program and arguments; only when the user clicks "Add" do they become custom commands. `{path}`, `{paths}`, and `{dir}` work the same as in custom commands.

## Compare extensions

`compare` in `manifest.json` declares a page that compares two files or two folders. The app opens it from **Compare** in the context menu and **Compare panes...**. A compare-only extension omits `entry`, `extensions`, and `maxBytes` at the top level. Your extension is used instead of the built-in `savvy-compare`; with several installed, the first by `id` wins.

```json
{
  "api": 1,
  "id": "so-sanh",
  "name": "So sánh",
  "version": "1.0.0",
  "compare": { "entry": "index.html", "maxBytes": 1048576 }
}
```

```js
import { sfeCompare } from "/_sdk/sfe-viewer.js";

sfeCompare({
  async open(left, right, ctx) {
    if (left.isFolder) {
      const { diffs } = await ctx.list();
      document.body.textContent = diffs.filter((d) => d.status !== "same").map((d) => `${d.rel}: ${d.status}`).join("\n");
    } else {
      const [a, b] = await Promise.all([ctx.file("left").text(), ctx.file("right").text()]);
      document.body.textContent = a === b ? "=" : "≠";
    }
  },
});
```

- `left`, `right`: `{ name, isFolder, size }`. Both are files or both are folders.
- `ctx.file(side, entry?)`: `read`, `readAll`, and `text` as for viewers, plus `size`. They read to the current end of the file, which may differ from `size` if it changed after listing; `isCut(bytes)` tells whether `maxBytes` cut the result of `readAll` short. For folders, pass an entry returned by `list`; no other file can be read.
- `ctx.list({ content })`: `{ diffs, complete }`. Each entry has `rel`, `status`, `isFolder`, and the size and modification time of each side. `status` is `same`, `onlyLeft`, `onlyRight`, `newerLeft`, `newerRight`, `different`, or `unknown` (could not be read). By default files of equal size and time count as `same`; `content: true` compares their bytes. Hidden, system, linked, and online-only items are left out. `complete` is `false` after 100,000 items.
- `ctx.copy(to, rels)`: asks to copy listed items to side `to`. The app shows its own confirmation; resolves to `false` if the user declines.
- `ctx.close()`: closes the comparison. The page has the keyboard, so call this on Escape.
- `ctx.theme`, `ctx.lang`, `theme()`, the 5-second limit, and the sandbox are the same as for viewers.
