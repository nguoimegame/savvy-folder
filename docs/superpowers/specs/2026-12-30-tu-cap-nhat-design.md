# Install the new version from inside the app (SYS-23)

2026-12-30. The user wants the new-version notice to have a button that updates right away. SYS-21 only opened the website, leaving people to download, close the app and click through the installer.

| Part | Implementation |
|---|---|
| Check | Unchanged from [SYS-21](2026-12-30-bao-ban-moi-design.md): once a day. Now **on by default**, decided by the user on 2026-12-30 so that people actually learn about fixes. Can be turned off in Settings > System; a saved "off" is kept |
| Notice | "Update" button next to savvyfolder.com. Nothing is downloaded before the click |
| Source | `github.com/nguoimegame/savvy-folder/releases`. The address is built from the checked version number, not read from the network. HTTPS only, including after redirects |
| Verification | `latest.json` now carries the installer's SHA-256, taken from `RELEASE` in `scripts/build-site.mjs`. The file is hashed back from disk; on a mismatch it is deleted and never run |
| Handover | The app runs the installer with `/UPDATE /D=<current folder>` and closes. The installer waits up to 15 seconds for it to close, shows only the progress page, then opens the app again. Tabs are restored as usual |
| Other windows | Each window is its own process. If one is still open, the installer asks to close it and retry, as it already did |
| Work in progress | Refused while files are being copied, deleted, compressed or converted; checked before and after the download |
| Copies not from the installer | No `uninstall.exe` next to the app (zip, built from source): only the website button, as before |

## What the hash does and does not prove

SYS-21 left this feature out because the installer is unsigned. The hash comes from a different host than the file, so a damaged download or a swapped release file is caught. The website is deployed from the same GitHub repository, so someone who takes over that repository could change both. That is the same trust as downloading by hand. One difference: a file downloaded by the app has no Mark of the Web, so SmartScreen does not show its warning. Once releases are signed, the app should also check the signature.

## Non-goals

- Updating without asking: the user decides when the app closes.
- Download percentage: the installer is 8 MB.
- Updating from 0.2.0 and earlier this way: those versions do not have the button. The first update that uses it is the one after the release containing this change.
