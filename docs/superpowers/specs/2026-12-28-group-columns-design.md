# Grouping, columns, per-folder view memory (batch 2C: VIEW-6, 8, 9, 10)

- Group by Name, Date modified, Type, Size. The core sorts by group first, then by the active sort column, and returns the item count per group. Collapsing groups is not supported yet.
- Columns: right-click the header row to toggle Date modified, Date created, Type, Size, Dimensions, Authors; drag the left edge to resize; drag one header onto another to reorder. Column settings are global across folders. Dragging uses mouse events because Tauri on Windows blocks HTML5 drag-and-drop.
- Dimensions and Authors are read per visible row (in the thumbnail renderer process), so they cannot be sorted by. Online-only files are left blank to avoid downloading them.
- Each folder remembers its view mode, sort order, and grouping (localStorage, last 500 folders). Folders without custom changes use the defaults, like File Explorer.
- Search results keep the original three columns and do not group.
