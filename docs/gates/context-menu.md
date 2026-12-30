# Gate: context menu (2026-12-25)

Test machine: same machine as phase 1. Release build. Run: `node scripts/gate-menu.mjs`.
If an app window is already open, set `WEBVIEW2_USER_DATA_FOLDER` to another directory so the test instance runs separately.

| Measurement | Threshold | Result |
|---|---|---|
| Right-click right after app launch, until menu finishes rendering | 50 ms | 26 ms |
| Subsequent clicks (15 runs, 5 item types), median / worst | 50 ms | 32 / 33 ms |
| "Other apps" populated with commands, right after app launch | none set | 2.2 seconds, runs in background |

Previously the menu only appeared after Windows finished collecting commands: that step alone took 81-211 ms, up to 489 ms for a newly encountered file type.

Tested in the real app: WinRAR, TortoiseGit, VS Code... appear with icons; creating a shortcut via "Other apps" refreshes the list automatically; Properties on a single file; Shift F10, arrow keys, Esc; menu near window corner; Space map; Dark theme; Show more options.

Not yet tested: Properties for multiple items at once, WinRAR or TortoiseGit commands running to completion, screen readers.

## Re-measurement (2026-12-28)

Right-clicking a PDF file previously took 60-67 ms (failed on all 4 runs): right-clicking also selects the file, so the PDF viewer loaded while the menu was drawing. Deferred PDF loading by 100 ms (`ui/src/details/Media.tsx`).

| Measurement | Threshold | Before | After (4 runs) |
|---|---|---|---|
| Right after app launch | 50 ms | 27-30 ms | 25-30 ms |
| Subsequent clicks, median / worst | 50 ms | 32 / 67 ms | 32 / 33 ms |
