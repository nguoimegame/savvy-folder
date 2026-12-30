# Four built-in viewers: Source Code, Markdown, CSV Table, Font (PREV-9 to PREV-12)

2026-12-29. User request: "build the first 4 extensions and bundle them with the app". The choices below were made by Claude, per instructions to decide the design independently.

**Goal:** the Text viewer only dumps raw text. Code needs syntax highlighting, Markdown and CSV need formatting, and fonts need previews.

## Implementation

| Code | Extension | Implementation |
|---|---|---|
| PREV-9 | `savvy-code` | `highlight.js`, line numbers, colors from theme. Render text first, highlight afterward. Skip highlighting over 300,000 characters, or if a continuous token reaches 1,000 characters. Wrap lines and hide line numbers if any line exceeds 1,000 characters |
| PREV-10 | `savvy-markdown` | `marked` parses syntax, then DOM is built manually. Code blocks share `savvy-code`'s highlighting |
| PREV-11 | `savvy-csv` | Custom CSV parser. Auto-detects `,` `;` tab `\|` and `sep=` line. Click headers to sort ascending, descending, then original order. Parses numbers like `1.234,5` and `1,234.5`. Renders rows as scrolled, up to 500 columns |
| PREV-12 | `savvy-font` | Vietnamese sample sentence at 6 sizes, plus reports which Vietnamese characters are missing or if Latin characters are absent |

- **IDs prefixed with `savvy-`** to avoid colliding with user-written extensions: on ID collision, the user's extension is rejected. User viewers still take precedence for the same file extension.
- **Libraries** are declared in `ui/package.json`, so licenses are included in the installer automatically. `scripts/vendor-viewers.mjs` copies the runtime builds into `extensions/`; tests fail if the two copies diverge.
- **Markdown never concatenates HTML strings.** Inline raw HTML keeps only text and image names. External links only show the URL on hover, and external images only show their name, because the sandbox frame has no network access and cannot read other files.
- **Detecting missing font glyphs:** measure character width against two different fallback fonts; if the width changes, the glyph was rendered by the fallback font. This also works with `woff2`. Results reflect what the browser can draw, including glyphs composed from a base letter and combining diacritic.
- **SDK adds `ctx.lang`** (`"vi"` or `"en"`) so viewers match the app language.
- The Text viewer only handles `txt`, `log` now.

## Out of scope

- Excel as tables, Word preserving layout: the app always uses its built-in Office viewer; that is separate work.
- Showing images next to a Markdown file: would require letting the viewer read other files, breaking isolation.
- Toggle Markdown to raw source, editing files directly in the viewer: not requested.
- `ttc` fonts: browsers cannot load them from memory.
