# Compare extension (OPS-28)

Compare two files or two folders side by side, like Beyond Compare, delivered as an extension.

## Why the app changes too

A viewer extension can only read the one file being viewed. Comparing needs two items, so the
manifest gains a second kind of page, `compare`, with its own small set of requests. Everything the
user sees inside the comparison comes from the extension; another extension can replace it.

## Approaches

| Approach | Verdict |
|---|---|
| **`compare` page in the manifest, bundled `savvy-compare`** | Chosen. Same sandbox and CSP as viewers; users can install their own |
| `commands` extension that launches an external tool (Beyond Compare, WinMerge) | Already possible today, but needs the other program installed |
| Dialog built into the app | Not an extension |

## Implementation

| Part | Implementation |
|---|---|
| Manifest | `"compare": { "entry", "maxBytes" }`. An extension may have only this. User extensions win over the bundled one |
| Opening | Context menu: two selected items of the same kind, or "Select to compare" on one item and "Compare with ..." on another, in any folder. "Compare panes..." opens the same page for the two pane folders and replaces the old dialog |
| Requests | `list` (folders only), `read` (one side, only the two files or files returned by `list`), `copy`, `close` |
| Copying | The extension only asks. The app shows its own confirmation, then runs the existing `sync_folders`: Windows asks before overwriting, Ctrl Z undoes |
| Folder comparison | `core/compare.rs` also reports identical items, and can compare bytes. Items it cannot read are reported as such, never as identical |
| Folder view | Tree with both sides, differences-only filter, compare contents, copy selected items either way, open a file pair |
| Text view | Side by side, changed words highlighted, previous/next difference (F7, F8), ignore whitespace, differences only |
| Binary files | Position of the first differing byte |

A byte difference that leaves no differing line (line endings, encoding, whitespace) is stated
explicitly, and so is a comparison that stopped at `maxBytes`: "identical" is only shown when it is
true for the whole of both files.

## Non-goals

- Editing or merging text inside the comparison: it needs write access to file contents for sandboxed pages.
- Three-way merge, image and table comparison.
- Items inside ZIP files, and online-only files: reading those would download them.
- Deleting items to mirror a folder.
