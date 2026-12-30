# Letting AI use SavvyFolder

`sfe mcp` is an MCP server over stdio. At this stage AI is **read-only**: it cannot create, edit, rename, or delete files.

## Enabling

1. Open the app and click **Settings**.
2. Turn on the AI toggle. It is off by default.
3. Add at least one folder. AI can only read inside these folders.
4. Click **Copy MCP config** and paste it into your AI app's MCP configuration:

```json
{ "mcpServers": { "savvyfolder": { "command": "C:\\path\\to\\sfe.exe", "args": ["mcp"] } } }
```

**Privacy:** if the AI runs in the cloud, file names and contents it reads will leave your machine.

Turning off the toggle or removing a folder takes effect on the next call with no restart required. A corrupted or unreadable `settings.json` is treated as disabled.

`sfe.exe` is built with `cargo build --release -p sfe-cli`.

## Tools

All paths must be absolute (`C:\...`) and inside an allowed folder. Unknown parameter names return an error.

| Tool | Parameters | Returns |
|---|---|---|
| `list_roots` | none | `{ roots }`. Call this first |
| `list_folder` | `path`, `offset` = 0, `limit` = 200 (max 500) | `{ total, items }`, folders first, sorted by name, hidden items excluded |
| `file_info` | `path` | a single `item` |
| `read_text` | `path`, `offset` = 0, `max_bytes` = 65536 (max 262144) | `{ text, size, truncated, next_offset }` |
| `find_by_name` | `root`, `query`, `limit` = 50 (max 200) | `{ items, stopped_early }` |

`item` is `{ path, name, kind: "file" | "folder", size, modified }`; `modified` is ISO 8601 (UTC), and `size` for folders is `null`.

- `read_text`: when `truncated` is `true`, call again with `offset` = `next_offset`; concatenating the `text` chunks reproduces the exact file with no lost characters. A single read may be a few bytes shorter than `max_bytes`. Supports UTF-8, UTF-16 with BOM, and windows-1258.
- `find_by_name`: case-insensitive and ignores Vietnamese accents, searches subfolders, does not follow junctions or symlinks. `stopped_early` is `true` when hitting `limit` or exceeding 10 seconds: narrow `root` or `query`.

## Errors

Errors return a result with `isError: true` and body `{ "code", "message" }`; the connection stays open. `message` is in Vietnamese.

| `code` | Meaning | Recommended action |
|---|---|---|
| `disabled` | AI access is disabled, or action modifies files | Ask the user to enable it in Settings |
| `outsideScope` | Path is outside allowed folders, relative, contains `..`, or uses `\\?\` prefix | Call `list_roots` and use a path inside one |
| `notFound` | File, folder, or tool does not exist | Verify with `list_folder` |
| `accessDenied` | Windows denied read access | Skip this item |
| `driveGone` | Drive or network share is no longer available | Inform the user |
| `cloudOnly` | File is online-only; the app does not auto-download | Ask the user to download it locally |
| `unsupported` | Binary file, or not a file | Use `file_info` instead of `read_text` |
| `invalid` | Invalid parameters | Read `message` and fix parameters |
| `io` | Other read error | Retry once |
