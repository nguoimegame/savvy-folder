# Phase 1 gate results

Test machine: i7-13700, 32 GB RAM, NVMe SSD, Windows 11. Release build.

## Gate 1: 100,000-file listing (2026-12-25)

| Metric | Result | Target | |
|---|---|---|---|
| First row visible, cached folder (median of 5 runs) | 38 ms | under 100 ms | pass |
| Scroll 8 rows per frame for 5 seconds, p95 frame time | 18.1 ms (median 17.6) | at most 20 ms | pass |
| Idle RAM, private working set, 7 processes | 200 MB | under 300 MB | pass |

11 of 285 frames showed gray placeholder rows while scrolling at that speed (about 17,000 px/s).

Rust core alone (`cargo test -p sfe-core --release --test perf -- --ignored`): first result 13 ms, full read 393 ms, resort 20 ms.

Re-measure: `node scripts/gate-scroll.mjs` (set `CARGO_TARGET_DIR` if built elsewhere).

## Gate 2: context menu (2026-12-25)

**Pass.** In the real app, right-clicking a file shows the Windows menu with icons: WinRAR, TortoiseGit, Notepad++, Open with Code, Edit with IntelliJ IDEA, Send with Quick Share, Scan with Microsoft Defender. Choosing Properties opens the dialog for the right file.

- 7-Zip is not installed on this machine; TortoiseGit was used as the sample (`SFE_EXPECT_MENU=TortoiseGit cargo test -p sfe-shell`).
- Test method: right-click via WebView2 debugging, then send keys directly to the `sfe-shell-host.exe` process. Not yet tested by a human with a real mouse (for example, clicking outside to dismiss the menu).
- Release builds must include the host: `cargo build --release -p savvyfolder -p sfe-shell -p sfe-cli`.

## Gate 3: dragging files to other apps

**Unconfirmed: requires a human dragging with a real mouse.** Code is in place (`src-tauri/src/drag_out.rs`, copy-only), UI tests for which rows get dragged pass, and the release build succeeds. No real drag-and-drop has been performed yet.

To test, using a folder with sample files only:

1. Drag a file into File Explorer: a copy is created and the original remains intact.
2. Drag a text file into Notepad: Notepad opens it.
3. Press Esc mid-drag: nothing happens.
4. Select multiple files (Ctrl + click) and drag: all of them go together.

## Viewer sandboxing (2026-12-25)

**Pass:** `node scripts/check-sandbox.mjs` returned `0 lọt, app vẫn phản hồi` (clicking another row while the viewer was hung: 24 ms; after 5 seconds the viewer reported an error).

Extension CSP alone is not enough. Control test with network blocking removed from `tauri.conf.json`: 7 leaks reached the counting server (`preconnect`, WebRTC over UDP and TCP, iframe self-navigation, including from a child iframe created by the extension). Therefore the embedded browser has network blocked via `additionalBrowserArgs`: dead proxy, no hostname resolution, and WebRTC disallowed from using UDP outside the proxy.

Not measured: DNS queries (the test ran against an IP address).

Tauri injects its IPC bridge into the iframe, but calls from there do not reach Rust (verified with `set_theme`, with a control call from the main frame).

## Full suite after adding AI, Settings, and docs (2026-12-25)

| Check | Result |
|---|---|
| `cargo test --workspace` | 71 passed, 0 failed (100,000-file benchmark run separately) |
| `npm --prefix ui test -- --run` | 39 passed, 0 failed |
| Gate 1 re-measured | first row 37 ms, p95 18.3 ms, RAM 204 MB |
| Viewer sandboxing re-measured | 0 leaks, app still responsive |
| CSV example copied verbatim from `docs/extending/viewer.md` | `sfe ext check` valid, renders as a table in the app |
| Settings in the real app | enabling AI and adding a folder writes `settings.json` correctly; invalid folder reports an error |

Not tested: the "Copy MCP config" button with the real clipboard, and connecting a real AI app to `sfe mcp` (tests used `rmcp`'s MCP client).

## After full branch review (2026-12-25)

Fixed 1 critical bug and 8 major bugs. Re-measured: `cargo test --workspace` 85 passed, UI 45 passed, first row 37 ms, p95 18.2 ms, RAM 202 MB, sandboxing 0 leaks.

Verified in the real app:

- File name ending with a dot: does not open a menu for it, shows the reason. Folder named `kho.` opens itself correctly.
- Double-clicking a `.cmd` file: Windows runs it.
- After Properties from the real menu: folder refreshes while preserving scroll position and selection.
