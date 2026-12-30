# ZIP files (batch 5A: WIN-1, WIN-3)

- ZIP files open like folders (listed via the `zip` crate); opening an inner file extracts it to a temp directory.
- "Compress" button and menu item (creates `<name>.zip` next to the selection), and "Extract" (to a folder named after the ZIP file; when inside a ZIP, extracts the selected items).
- Never overwrites; archive entries escaping the target path (`..`, drive letters) are skipped; does not follow junctions when compressing. Undoable.
- Not yet supported: editing ZIP contents, password-protected ZIPs, 7z/rar.
