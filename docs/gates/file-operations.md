# Gate results: file operations

Test machine: same machine as phase 1. Release build.

## Automated (2026-12-25)
- `cargo test --workspace --locked`: all passed.
- `npm --prefix ui test -- --run`: 190 passed (re-run after review fixes); `npm --prefix ui run build`: passed.
- `node scripts/gate-scroll.mjs`: first row under 100 ms (first run 43 ms), scroll p95 16.8 ms (max 20), idle RAM 212 MB (under 300).

## Smoke test in real app, sample files only (2026-12-25)
Passed: Ctrl Shift N then name; F2 rename preserving extension; Ctrl C then Ctrl V to another folder; Delete to Recycle Bin; Ctrl Z restore; Ctrl X then Ctrl V, then Ctrl Z move back.
Build the UI (`npm --prefix ui run build`) before building the app, otherwise the app bundles the old UI.
Pasting a second time into a folder that already has a file with the same name: the Windows "Replace or Skip Files" dialog appears.

## Needs manual testing (sample files only)
1. Name conflict dialog: choose Replace, then Ctrl Z. App must report that overwritten items cannot be recovered.
2. Copy a large file: observe progress, click Stop midway, then Ctrl Z.
3. Cut in the app and paste in File Explorer, and vice versa.
4. Delete on a USB or network drive: Windows must confirm before permanent deletion.
5. Delete, Paste, Rename triggered from the context menu.
6. Close the app during a copy: the copy dialog must finish on its own.
7. Verify whether Windows dialogs appear in front of the app window.
