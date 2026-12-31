# SavvyFolder

A file explorer for Windows 11, built with Rust (Tauri 2) and React.

It aims to replace the File Explorer window for everyday use: large folders open fast, search ignores accents, and mistakes can be undone.

**[Download for Windows 11](https://github.com/nguoimegame/savvy-folder/releases/latest)** · [Website](https://savvyfolder.com) · [Report a problem](https://github.com/nguoimegame/savvy-folder/issues)

![SavvyFolder showing a folder, with a Markdown preview on the right](docs/images/app.png)

**Watch the 40-second intro** (English narration):

[![Play the SavvyFolder intro video](site/images/intro.webp)](site/video/intro.mp4)

SavvyFolder is open source. If you find it useful, please [give it a star on GitHub](https://github.com/nguoimegame/savvy-folder) ⭐ to help more people discover it.

**Status:** version 1.1.0. Windows only. The interface comes in 88 languages.

- [Install](#install)
- [Features](#features)
- [Compared with File Explorer](#compared-with-file-explorer)
- [Shortcuts](#shortcuts)
- [Privacy and safety](#privacy-and-safety)
- [Extending](#extending)
- [Development](#development)
- [Known limits](#known-limits)
- [License](#license)

## Install

1. Download the `setup.exe` file from the [latest release](https://github.com/nguoimegame/savvy-folder/releases/latest).
2. Double-click it. You need Windows 11 but not administrator rights.
3. The file is not code-signed yet, so Windows SmartScreen may warn you: choose **More info > Run anyway**.

To make SavvyFolder the default for opening folders, turn it on in the app's Settings. The button to restore File Explorer is there too. To uninstall, go to Windows Settings > Apps.

### Check your download

Each release page lists the SHA-256 of the installer. GitHub Actions builds the installer from the source code in this repo, and you can verify that with the [GitHub CLI](https://cli.github.com). Run this in the folder that holds the file, with the version you downloaded:

```powershell
gh attestation verify SavvyFolder-1.1.0-setup.exe -R nguoimegame/savvy-folder
```

## Features

- **Fast on large folders.** A folder of 100,000 files opens in about a quarter of a second. See the [measurements](#compared-with-file-explorer).
- **Search that forgives.** Accents are optional, and it can look inside documents, images and PDFs.
- **Undo.** Go back on moves, renames and normal deletes.
- **Space map.** See what fills your drive and clean it up on the spot.
- **Quick look.** Press `Space` to preview images, video, PDF, code, Office text and many other types.
- **Dual pane and tabs.** Work in two folders side by side.

| Space map | Dual pane, dark theme |
|---|---|
| ![Space map showing folders and files as tiles sized by disk use](site/images/map-1000.webp) | ![Two folders side by side in a dark theme](site/images/dual-dark-1000.webp) |

### Full list

| Area | What you get |
|---|---|
| Home | Drives with free space, recent folders, recent files grouped by day with thumbnails and a type filter, a filter box for the whole page, cleanup tools |
| Navigation | Tabs (reorder, detach into a window, reopen closed ones), dual pane, nested columns, pinned folders, folder tree, address bar with suggestions that understands `%APPDATA%` and `shell:` |
| File list | 8 views, thumbnails, sorting by any column, grouping by name, date, type or size, folder sizes in the list, automatic refresh when other apps change files |
| Search | All subfolders, accent-insensitive; filters for extension, size and date; file contents and text inside images and PDFs; plain-language queries in English or Vietnamese, such as `docs under 1gb` |
| Space map | See which folder takes up space, then delete or move it right there; shows size by file type and which folders grew since the last scan |
| File operations | Undo and redo, a copy queue with pause, a shelf for collecting files from several places, suggested destination folders |
| Renaming and sorting | Batch rename with preview, file name suggestions based on content, rules that sort folders after you approve |
| Free up space | Clear temporary files and Chrome, Edge and Firefox caches; uninstall apps, largest first; review Downloads. Nothing is removed until you choose and confirm |
| Duplicates and versions | Find duplicates, similar photos, and blurry or dark ones; group versions of a document and compare their text. Files change only after you choose and confirm |
| Compare | Two files or two folders side by side: changed lines and words, contents of equal-looking files, copying either way. Built as an extension, so you can replace it |
| Archives | Browse ZIP files like folders, drop files into a ZIP, password-protected ZIP; extract RAR, 7z and TAR |
| Preview | Space for quick look; images, video, audio, PDF, highlighted source code, Markdown, CSV, JSON, fonts, HEIC, TIFF, Photoshop, EPUB, 3D models, SQLite, email; text from Word, Excel and PowerPoint; MD5 and SHA-256 |
| Advanced | Command palette, custom shortcuts, custom commands, Git status, color labels, batch image conversion, open Terminal here |
| Appearance | 12 built-in themes (6 light, 6 dark), can follow Windows, or write your own; 88 languages |
| Performance | Put chosen apps in Windows efficiency mode while you are not using them; choose which apps start with Windows |
| Windows | Right-click commands from other apps, Recycle Bin, can be the default for folders and Win E |
| Network and cloud | Network drives, FTP, SFTP, WSL, OneDrive status; Google Drive, OneDrive, Dropbox, MEGA and TeraBox websites in the main pane |

### Search syntax

| Type | Meaning |
|---|---|
| `ke hoach` | Name contains both words, accents optional |
| `ext:docx;pdf` | By extension |
| `size:>10mb` | Larger than 10 MB |
| `dm:7days` | Modified in the last 7 days |
| `"bao cao" !nhap` | Contains this exact phrase and not "nhap" |
| `*.jpg \| *.png` | Matches either pattern |

## Compared with File Explorer

Seven runs, same folder, same window size. Values are medians, with the fastest and slowest runs in brackets.

| Task | SavvyFolder | File Explorer | Result |
|---|---|---|---|
| New window, folder of 5,000 files | **609 ms** (556–623) | 673 ms (638–694) | SavvyFolder slightly faster |
| Open a folder of 5,000 files | 227 ms (208–258) | **187 ms** (158–271) | File Explorer slightly faster |
| Open a folder of 100,000 files | **242 ms** (224–284) | 923 ms (774–1,016) | SavvyFolder 3.8× faster |
| Reverse name order, 100,000 files | **119 ms** (99–124) | 466 ms (409–485) | SavvyFolder 3.9× faster |
| Find 1 file among 100,000, not indexed | **98 ms** (91–128) | 2,704 ms (2,096–2,727) | SavvyFolder 27× faster |
| Open a ZIP with 20,000 entries, first time | **266 ms** (184–291) | 1,703 ms (1,350–1,851) | SavvyFolder 6.4× faster |
| Open that ZIP again | 264 ms (198–292) | **184 ms** (168–205) | File Explorer faster |
| RAM with 100,000 files open (measured once) | 194 MB, 10 processes | **162 MB**, 1 process | File Explorer lighter |

In short: SavvyFolder is clearly ahead on large folders, search and ZIP files. On small folders the two are about equal. File Explorer uses less RAM.

- Machine: i7-13700, 32 GB RAM, NVMe SSD, Windows 11 Pro build 26300, with Windows Defender on.
- Measured on 29 December 2026, before version 1.0.0. Not measured again since.
- A script captures the window from outside about every 27 ms and records when the list is complete. Treat differences under about 50 ms as a tie. File Explorer's search box could not be captured, so its list was read through UI Automation.
- One warm-up run fills the disk cache and is not counted.
- In folders that Windows has indexed, File Explorer search may be much faster. That case was not measured. Neither were thumbnails, copying, network drives or slower machines.

To repeat it, build the release version (see [Build from source](#build-from-source)), close the app and run this. It takes about 6 minutes and opens and closes some windows.

```powershell
node scripts/bench-explorer.mjs
```

## Shortcuts

| Key | Action |
|---|---|
| `Ctrl K` | Search subfolders |
| `Ctrl F` | Filter the current folder |
| `Ctrl L` | Type a path |
| `Ctrl Shift P` | Command palette |
| `Space` | Quick look |
| `Ctrl T`, `Ctrl W`, `Ctrl Shift T` | New tab, close tab, reopen closed tab |
| `Ctrl Shift D` | Dual pane |
| `Ctrl Z`, `Ctrl Y` | Undo, redo |
| `Ctrl Shift V` | Paste into the copy queue |
| `Ctrl Shift C` | Copy path |
| `Ctrl Shift 1` to `9` (except `4`) | Change view |

Most general shortcuts can be changed in Settings.

## Privacy and safety

- **Your files stay on your PC.** The interface has no network access.
- **AI is off by default.** When on, semantic search and AI summaries only call a model running on your own machine (LM Studio, Ollama). AI access through MCP is separate, see [Extending](#extending).
- **Update check, once a day.** The app asks savvyfolder.com for the latest version number. The request carries nothing about you or your files; as with any website, the server sees your IP address. Turn it off in Settings > System. The app downloads a new installer from GitHub only when you click Update, and checks its SHA-256 before running it.
- **Cloud drive pages are the real websites.** Google Drive, OneDrive, Dropbox, MEGA and TeraBox connect only when you open them, and run apart from the app, without access to your files or its commands.
  - Your sign-ins stay on this PC. To remove them, sign out on the site or uninstall the app.
  - Microsoft SmartScreen warns about dangerous sites on these pages, which involves sending addresses to Microsoft, as in Edge.
- **Normal deletes go to the Recycle Bin** and can be undone. `Shift Delete` and the disk cleanup tool delete permanently.
- **Commands from other apps run in a separate process.** If a right-click extension hangs, SavvyFolder keeps working.
- **Third-party file viewers are sandboxed:** no network, and they can read only the file being viewed, or the two items being compared.

Settings, themes and your own viewers are stored in `%APPDATA%\SavvyFolder`.

### Code signing policy

Releases are not code-signed yet; see [Check your download](#check-your-download). We are applying to the [SignPath Foundation](https://signpath.org) for free code signing; the application has not been approved yet.

- Committer, reviewer and release approver: [nguoimegame](https://github.com/nguoimegame).
- Privacy: once a day, this program requests the latest version number from savvyfolder.com, unless the user turns that off in Settings > System. It will not transfer any other information to other networked systems unless specifically requested by the user or the person installing or operating it.

## Extending

| To | Read |
|---|---|
| Recolor the app with one JSON file | [Writing a theme](docs/extending/theme.md) |
| Preview more file types | [Writing a viewer](docs/extending/viewer.md) |
| Let an AI read files through MCP | [Using with AI](docs/extending/ai.md) |

AI access is off by default. When on, the AI can only read inside folders you choose, and cannot change or delete anything. If the AI runs in the cloud, the names and contents of the files it reads leave your machine.

## Development

```
ui (React) ──IPC──> src-tauri (app) ──> crates/shell ──> crates/core
                                        crates/cli (sfe, MCP) ──┘
```

| Folder | Contents |
|---|---|
| `crates/core` | Listing, search, space map, undo journal, settings |
| `crates/shell` | Everything that touches the Windows Shell, and the `sfe-shell-host.exe` helper process |
| `src-tauri` | Connects the interface to the two above |
| `ui` | React interface |
| `crates/cli` | `sfe.exe`: MCP server, theme and viewer checks |

### Run and test

Run the dev version, where interface changes show up immediately (run `npm --prefix ui ci` once first):

```powershell
powershell -ExecutionPolicy Bypass -File scripts/dev.ps1
```

Run the tests. Build the interface first, because the app embeds `ui/dist` at compile time:

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

### Build from source

You need:

- Windows 11 with WebView2 (included in Windows 11).
- A recent stable [Rust](https://rustup.rs), with Visual Studio Build Tools (C++).
- [Node.js](https://nodejs.org) 24.

From the repo root, in PowerShell:

```powershell
npm --prefix ui ci
```

```powershell
npm --prefix ui run build
```

```powershell
cargo build --release --workspace
```

Run `target\release\savvyfolder.exe` without installing. Keep `sfe-shell-host.exe` next to it: the right-click menu and thumbnails need it.

To create the installer `target\package\SavvyFolder-<version>-setup.exe`, run these two as well. The first time, the second one downloads NSIS (2.4 MB) into `target\tools`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
```

To avoid that download, skip the last command: unzip `target\package\SavvyFolder.zip` and run `install.ps1`; `uninstall.ps1` in the installed folder removes it. The app installs into `%LOCALAPPDATA%\Programs\SavvyFolder`.

### Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) to send a change. Design notes: [architecture](docs/architecture.md), [feature list](docs/feature-tracking.md), [performance](docs/gates/performance.md).

## Known limits

- All interface languages except Vietnamese and English are machine-translated and have not been reviewed by native speakers; fix them in `ui/src/i18n/locales/<code>.json`. Plain-language search understands only English and Vietnamese.
- The Windows Open/Save dialogs, desktop and taskbar are not replaced. That is out of scope.
- Phones and cameras over USB (MTP): you can open them, copy files to Downloads and paste files in, but not delete or rename on the device.
- Cutting files from a ZIP removes them only when you paste inside the app, and that cannot be undone. Password-protected RAR needs 7-Zip or WinRAR installed; RAR passwords with accented characters may fail.
- SFTP (`sftp://name@host/folder` on the Network page) signs in with SSH keys only, and cannot delete or rename on the server.
- FTP uploads have no progress bar or cancel button, and empty folders are not created.
- Color labels survive renames and moves within one NTFS drive, but are lost when a file moves to another drive.

## License

Copyright (C) 2026 nguoimegame

Released under the [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). You may use, change and share it; if you distribute the app or a modified version, you must provide the source code under the same license. There is no warranty.

Libraries bundled in this repo are listed in [extensions/THIRD-PARTY.md](extensions/THIRD-PARTY.md). The installed app includes `THIRD-PARTY-LICENSES.txt` with the licenses of every library it uses.
