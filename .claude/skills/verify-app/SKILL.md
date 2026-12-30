---
name: verify-app
description: Use when building, testing, launching, measuring or packaging SavvyFolder, before claiming a change works, or when the app shows an old UI, a gate script cannot connect ("Không nối được vào app"), or another copy of the app is open.
---

# Build, test, and run the app

Run from the repo root, in PowerShell.

## 1. Tests (matching CI)

CI runs automatically on PRs when the repo is public; when private, it only runs when triggered manually. You still must run the full suite locally before opening a PR. For docs-only PRs (listed in `.github/workflows/test.yml`), CI skips build and tests, and you do not need to run them locally either.

Build the UI first: Tauri embeds `ui/dist` at compile time.

```powershell
npm --prefix ui run build
```

Then run both test suites, which can run in parallel:

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

Running in parallel puts heavy load on the machine, and timing-sensitive UI tests can fail (seen in `App.find.test.tsx`). If a test fails, re-run the entire UI suite on its own; if it still fails, it is a real bug. Report both runs.

While editing, run a subset: `npm --prefix ui test -- --run App.menu`, `cargo test -p sfe-core --test listing`. Run the full suites before reporting done.

## 2. Release build

```powershell
cargo build --release --workspace
```

`--workspace` is required: the app needs `sfe-shell-host.exe` and `sfe.exe` next to it. If `ui/src` changed, re-run `npm --prefix ui run build` first, or the app will show the old UI.

## 3. Run the real app, isolated from the user's instance

The user may already have the app open. Set all three variables before any command that launches the app or runs `gate-*`:

```powershell
$env:SFE_DATA_DIR = "$env:TEMP\sfe-thu\data"; $env:WEBVIEW2_USER_DATA_FOLDER = "$env:TEMP\sfe-thu\webview"; $env:SFE_DEBUG_PORT = "9444"
```

| Variable | Isolates |
|---|---|
| `SFE_DATA_DIR` | `settings.json`, themes, extensions |
| `WEBVIEW2_USER_DATA_FOLDER` | `localStorage`, WebView2 process |
| `SFE_DEBUG_PORT` | Port Playwright connects to (default 9333) |

Environment variables only last for a single shell invocation, so set them in the same command as the script. To test interactions automatically, write an `.mjs` script using `launch(["--open", dir])` from `scripts/app.mjs`, following `scripts/gate-menu.mjs`. Only operate on sample files you created yourself. Only terminate processes you started (`app.close()`), never by process name.

The cloud storage pages (Google Drive, Dropbox…) fail to open when `WEBVIEW2_USER_DATA_FOLDER` is set: it forces both webviews into one profile. To test them, leave it unset and build with another identifier, in its own target folder: `$env:TAURI_CONFIG = '{"identifier":"app.savvyfolder.thu"}'; $env:CARGO_TARGET_DIR = "target\thu"`.

While Playwright is attached, the PDF viewer only shows a dark background; this is not an app bug. To see the PDF: schedule selecting the file in the page, call `app.browser.close()` to disconnect before the file is selected, then capture the window from Windows (`PrintWindow`, flag 2).

For quick previews while editing the UI: `scripts/dev.ps1`. This skips network isolation, so do not use it to draw conclusions about sandboxing.

## 4. Measurement gates, chosen by what changed

| Changed | Run | Threshold |
|---|---|---|
| Listing, folder reading | `node scripts/gate-scroll.mjs` | first row < 100 ms, p95 ≤ 20 ms, RAM < 300 MB |
| Context menu | `node scripts/gate-menu.mjs` | 50 ms |
| Search | `node scripts/gate-search.mjs` (`--no-idle` skips the 5-minute idle RAM wait) | first result < 300 ms, RAM < 300 MB |
| Space map | `node scripts/gate-space.mjs` (over 5 minutes) | first tile < 500 ms, RAM < 300 MB |
| Extensions, CSP, `tauri.conf.json`, `ext_protocol.rs` | `node scripts/check-sandbox.mjs` | `0 lọt, app vẫn phản hồi` |
| Themes, manifests | `cargo run -p sfe-cli -- theme check <file>` / `ext check <folder>` | exit code 0 |

`gate-scroll` and `gate-search` need the 100,000-file sample dataset, generated once:

```powershell
cargo test -p sfe-core --release --test perf -- --ignored
```

Run gates one at a time, with no other builds or tests running: running concurrently skews measurements.

## 5. Packaging

After steps 1 and 2: `powershell -ExecutionPolicy Bypass -File scripts/package.ps1` produces `target\package\SavvyFolder.zip`; then `scripts/setup.ps1` produces `SavvyFolder-<version>-setup.exe`. Test the installer with `setup.ps1 -App SavvyFolderThu` and run it with `/S /D=<test folder>`: separate name, shortcuts, and registry keys. `install.ps1` and the real installer install onto the user's machine: only run them when requested.

## Reporting results

Record the commands run, passing test counts, and measurements; and list **not tested** separately (real mouse drag-and-drop, Windows dialogs, USB drives, and network shares usually belong here).

Before releasing: test the installer on a clean Windows machine with `scripts/sandbox/start.ps1`, per `docs/gates/may-sach.md`. Dev machines already have Visual C++ installed, so missing runtime libraries will not show up there.
