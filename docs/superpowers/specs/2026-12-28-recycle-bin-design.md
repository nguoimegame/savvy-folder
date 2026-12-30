# Recycle Bin (batch 5C: WIN-4)

- "Recycle Bin" page in the sidebar: reads `$I`/`$R` pairs across all drives; name, original location, date deleted, size.
- Restore to original location (recreating folders if needed, without overwriting). Restore cannot be undone.
- Empty (`SHEmptyRecycleBinW`) after in-app user confirmation.
- Not yet implemented: permanently deleting individual items, sorting, and filtering on this page.
