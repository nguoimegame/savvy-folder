# Rename, New menu, clipboard (batch 4B: OPS-6 to 12)

- F2 with multiple items selected: `name (1)`, `name (2)`… in table order, each file keeps its extension; a single Ctrl Z reverts all of them. Tab / Shift Tab renames the next or previous item.
- New menu loads file types from `ShellNew` registry keys (Word, Excel, PowerPoint, ZIP, Bitmap, RTF); unregistered types are omitted. Shortcuts use the Windows wizard so they cannot be undone.
- Cut items appear dimmed; clipboard is rechecked when the window regains focus.
- Ctrl Shift C copies path, Alt Enter opens Properties.
- Space map: Ctrl V pastes into the selected folder tile (otherwise the viewed folder), F2 renames via a dialog. Search results: Ctrl V pastes into the folder being searched.
