# Network and system (group 8: SYS-1 to 6, remainder of NAV-6)

- "This PC" and "Network" pages browse via Shell (child process): phones, cameras, network computers, FTP (type `ftp://`). Open items, copy to Downloads; real folders on disk switch to List view. Only listed items can be opened or copied.
- Map and disconnect network drives using Windows dialogs. Network drives show size if the server responds within 1 second.
- Settings has a button to set the app as default for folders, drives, and Win+E (HKCU, no administrator privileges needed, with a revert button).
- When not the default, show a reminder banner below the address bar: explain what will change, with "Set as default", "Later" (snooze 7 days), and "Don't ask again" buttons. Once set, show how to try it and how to revert. Never change automatically without the user clicking. Use a banner instead of a dialog to avoid blocking current work.
- "Is default" means folders, drives, and Win+E all point to the exact running exe; if another app takes over one of them or the app moves, prompt again. If the registry cannot be read, do not prompt.
- Installer: `scripts/package.ps1` outputs a zip with `install.ps1`/`uninstall.ps1`. Not using `tauri bundle` yet because it requires installing `tauri-cli` and downloading NSIS.
- Limitation: no uploading to phones or FTP from within the app.
