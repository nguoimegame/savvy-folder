# Windows .exe installer (SYS-16)

2026-12-29. The user needs a single double-clickable installer file to replace the zip with `install.ps1` (SYS-6), and chose `.exe` with NSIS.

## Approach

| Approach | Pros | Cons |
|---|---|---|
| **NSIS with a custom script (chosen)** | 2.4 MB download; packages the exact folder produced by `scripts/package.ps1`; one file with multiple languages | Maintain one NSIS script ourselves |
| `tauri bundle` | Built-in script | Extra Tauri CLI download; have to re-declare the two helper `.exe` files and `extensions/`; still have to write registry cleanup |
| `.msi` with WiX | Suited for enterprise mass deployment | 41 MB download; per-user install and multiple languages are both more complex |

## Implementation

| Part | Implementation |
|---|---|
| Build | `scripts/setup.ps1` downloads NSIS, verifies SHA-256, renders the sidebar graphic from the app icon, and compiles `scripts/setup.nsi` |
| Install | Into `%LOCALAPPDATA%\Programs\SavvyFolder`, no administrator privileges required; Start menu shortcut; uninstall entry in Windows Settings |
| Upgrade / overwrite | Same location as the zip install. Replaces all of `extensions/` so no stale files remain; removes `install.ps1`, `uninstall.ps1` |
| App running | Prompts to close the app before copying. Silent install (`/S`) exits with code 2 without changing anything |
| Missing WebView2 (SYS-20) | After copying files, checks the registry and actual WebView2 files. If missing, asks whether to open Microsoft's download link. Does not block installation; silent install skips the prompt and still exits 0 |
| Uninstall | Deletes only files copied by the installer. Restores File Explorer if the registry key points specifically to this installation. Keeps user settings |
| Language | Follows Windows for languages built into NSIS; English otherwise. App-specific strings are only in Vietnamese and English |

## Non-goals

- Code signing: requires buying a certificate. Unsigned installers may trigger a SmartScreen warning.
- Automatically downloading and running the WebView2 installer: an unsigned installer that downloads and executes another file is easily blocked by antivirus software. Bundling it adds 2 MB for everyone, while Windows 11 usually already has WebView2.
- Auto-updates: the app commits to never connecting to the network on its own.
- Choosing an install folder in the UI: uninstall removes the `extensions` folder, so installing mixed into another folder is unsafe. The command line still supports `/D=`.
