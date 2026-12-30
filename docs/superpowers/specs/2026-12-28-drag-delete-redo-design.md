# Drag and drop, permanent delete, redo (batch 4A: OPS-1 to 5)

- Drop onto: folder rows, empty table space, sidebar tree, address bar, tabs. Same drive moves, different drive copies; Ctrl copies, Shift moves. Dropping back into the same location or onto itself is a no-op. Undoable. Dropping onto Space map and search results is not supported yet.
- Drag out: `SHDoDragDrop` replaces the `drag` crate, supporting copy, move, and shortcut creation. The app never deletes source files: the drop target performs the move.
- Shift Delete: the app prompts (focus defaults to Cancel) before deleting without the Recycle Bin. Not recorded in the undo log.
- Ctrl Y redoes the last undone operation, only when the undo completed cleanly; any new operation clears the redo stack.
