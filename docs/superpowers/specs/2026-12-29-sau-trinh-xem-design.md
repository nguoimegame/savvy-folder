# Six more viewers: JSON, special images, ebook, 3D, SQLite, email (PREV-13 to PREV-18)

2026-12-29. User request: "build the next batch of recommended extensions". Choices below were made by Claude under autonomous design instructions. Continues from the [first four viewers](2026-12-29-bon-trinh-xem-design.md), keeping all conventions established there.

## Approach

| Code | Extension | Approach |
|---|---|---|
| PREV-13 | `savvy-json` | Collapsible tree for `json`, `jsonl`, `ndjson`, `geojson`. Custom parser instead of `JSON.parse` to preserve key order, duplicate keys, and numbers beyond 2^53. Invalid files report line and column and show the raw text |
| PREV-14 | `savvy-photo` | HEIC via `libheif` (WebAssembly), multi-page TIFF via `utif2`, PSD and PSB by reading the merged image data at the end of the file directly |
| PREV-15 | `savvy-epub` | Custom chunked ZIP reader, decompressing only the active chapter. Includes table of contents and previous/next chapter buttons |
| PREV-16 | `savvy-3d` | `three.js` for `stl`, `obj`, `glb`. Drag to rotate; displays dimensions and triangle count. Re-renders only on change |
| PREV-17 | `savvy-sqlite` | `sql.js` (WebAssembly) on an in-memory copy so the source file is never written. Table picker, lazy row loading on scroll |
| PREV-18 | `savvy-email` | `postal-mime` reads `eml`. Shows sender, body, and attachment list |

- **Untrusted HTML** in emails and ebooks goes through `savvy-email/html.js`: rebuilt via DOM, keeping only presentational tags and stripping all styles and attributes. External links do not open; they only show their real URL on hover.
- **External images in emails** are not fetched, so senders cannot tell a message was opened. Embedded images still display.
- **Multi-file libraries** are bundled into a single file by `scripts/vendor-viewers.mjs` using Vite's built-in `rolldown`. The first line records the version, verified against `ui/package.json` by a test.
- **Licenses:** `libheif` is LGPL-3.0, compatible with a GPL-3.0 app; the rest are MIT or MIT-0.
- **Image decoding runs after signaling open**, since modern phone photos can take more than 5 seconds.

## Non-goals

- Saving or opening email attachments: the sandbox frame cannot write files.
- SQLite rows still in a `-wal` file: the viewer can only read the selected file.
- `obj` materials (separate `.mtl` file), multi-file `gltf`, Draco- or Meshopt-compressed GLB, KTX2 textures.
- Individual PSD layers; ICC color profiles, so CMYK images may have shifted colors.
- DRM-protected ebooks; embedded book fonts and custom styles.
- Outlook `msg`: completely different format, not requested yet.
