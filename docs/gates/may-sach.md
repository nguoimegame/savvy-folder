# Clean-machine install test

Uses Windows Sandbox: each launch is a fresh Windows machine, and closing it deletes everything. Takes about 15 minutes. Run before every release.

## One-time setup

Requires Windows 11 Pro, Enterprise, or Education, with virtualization enabled in BIOS. Open PowerShell **as administrator**:

```powershell
Enable-WindowsOptionalFeature -Online -All -FeatureName Containers-DisposableClientVM
```

Then restart the machine.

## Run

Test a published release, downloaded from savvyfolder.com like a real user:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/sandbox/start.ps1
```

Test a freshly built, unreleased installer:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/sandbox/start.ps1 -Setup target\package\SavvyFolder-0.1.1-setup.exe
```

Sandbox opens with a PowerShell window walking through each step. Follow along and answer `c` (yes), `k` (no), or `b` (skip). The report is written to `target\sandbox\out` on the host machine and remains after Sandbox closes.

## What is tested

| Step | Automated checks | Human checks |
|---|---|---|
| Machine | Windows version, WebView2, app not installed | |
| Download | SHA-256 hash, Mark of the Web, signature | Download button, SmartScreen warning |
| Install | Expected files, shortcuts, uninstall entry | No admin prompt |
| Open, use | Window responds, sample files intact | Accented names, search, preview, ZIP, right-click menu, undo |
| Default | Registry | Double-clicking a folder, Win+E |
| Uninstall while default | Clean files, clean registry, settings preserved | Prompt to close app, folders open in File Explorer again |
| Stability | Windows crash and hang logs | |

## What Sandbox cannot replace

- **Standard user account:** Sandbox always signs in as administrator. "No UAC prompt" is a good sign, not proof.
- **WebView2:** Sandbox takes files from the host machine but the registry from the base image, so the two can have mismatched versions and the app reports "Could not find the WebView2 Runtime" (hit on 2026-12-30). The script repairs this automatically and logs it in the report. Because of this, Sandbox does not tell you whether a real machine already has WebView2.
- **Real hardware:** GPU, multiple monitors, signed-in OneDrive, network drives, USB drives.
- **SmartScreen reputation:** changes over time and with download count, so future runs may differ.

## Scripting the app in Sandbox

The WebView2 debugging port did not open in Sandbox (seen on 2026-12-31), so Playwright and `scripts/app.mjs` cannot connect. Click buttons through Windows UI Automation instead, by name; Sandbox may start the app in a language other than English. `wsb exec` runs a script in a Sandbox that is already open.

## Results

No full manual pass has been run through the entire script yet.

| Date | Version | Result |
|---|---|---|
| 2026-12-30 | 0.1.0 | Failed: `sfe-shell-host.exe` reported missing `VCRUNTIME140.dll`. Fixed in 0.1.1 ([PR 97](https://github.com/nguoimegame/savvy-folder/pull/97)) |
| 2026-12-30 | Pre-0.1.1 fix build | Error dialog gone. Setting as default and uninstalling not tested yet |
| 2026-12-30 | 0.1.1 | Install, launch, use, set as default: pass. Silent uninstall (`uninstall.exe /S`, run by Claude): refuses while the app is open; once closed, uninstalls cleanly and folders open in File Explorer again. No crashes |
| 2026-12-30 | 0.2.0 | Pass, driven by Claude's automated clicking script rather than a human tester. Fresh install and upgrade over 0.1.1 via GUI: installer prompts to close when the app is running. Upgrade preserves settings and default-handler choice. Preview, accent-insensitive search, ZIP, delete then Ctrl+Z, checking savvyfolder.com for updates: pass. Uninstall while running and set as default: prompts to close app, uninstalls cleanly, folders open in File Explorer again. No crashes |
| 2026-12-30 | 1.0.0 | Pass, driven by Claude's script on the installer built by GitHub. Silent upgrade over 0.2.0, app opens, silent uninstall leaves nothing. Clearing caches: Edge 6.9 MB to 0, with cookies, passwords, history and preferences unchanged (Chrome and Firefox not installed; Chrome checked with a sample profile). Startup app turned off and on. Uninstalling a sample app through its own uninstaller. No crashes |
| 2026-12-31 | 1.1.0 | Pass, driven by Claude's script on the installer built by GitHub. Silent upgrade over 1.0.0 keeps settings, app opens and shows a folder, silent uninstall removes the folder, shortcut and uninstall entry, fresh install opens. Updating from inside 1.0.0 after publishing: the app offers 1.1.0, and clicking Update downloads, installs and reopens it in about 4 seconds; the new Home page opens. No crashes |

Not yet tested on 1.0.0 or 1.1.0: installing by clicking through the installer window, downloading via browser (so SmartScreen warning is unknown), elevation prompt (Sandbox has UAC disabled), Win+E key, right-click menu, rename then Ctrl+Z, launching from Start. The installer's "is running, please close the app" message only has Vietnamese and English strings, so Japanese Windows shows the English text.
