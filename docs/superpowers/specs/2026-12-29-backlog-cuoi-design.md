# Remaining backlog items

Build sequentially, one stacked PR per item.

| Code | Implementation |
|---|---|
| WIN-7 | Cut inside ZIP: extract to temp, put on clipboard with Cut effect. Pasting in the app copies out (renaming on collision), removing items from the ZIP only after all succeed; excluded from the undo journal |
| OPS-22 | Upload to FTP using Windows's `curl.exe`; credentials go via stdin, never on the command line |
| WIN-14 | Password-protected 7z read via the `sevenz-rust2` crate; RAR uses an installed 7-Zip |
| VIEW-21 | Also store the NTFS file ID for each label; if the path is gone, find it again by ID |
| SYS-3 | Phones and cameras appear in the sidebar when plugged in, browsed via Shell |
| SYS-9 | SFTP via Windows's `sftp.exe`, authenticated with SSH keys; Dropbox, Google Drive, and iCloud folders appear in the sidebar |
| SYS-10 | Extension manifests can declare commands; users enable each command individually after seeing the program it will run |
| SYS-13 | English UI: Vietnamese strings as keys, translation table, selectable in Settings |

## Out of scope

- Making releases public or switching the repo to public: the repo owner's decision.
- Storing SFTP or FTP passwords in the app: do not store user secrets.
- Reading RAR with UnRAR code: license is GPL-incompatible.
- Removing items from a ZIP when pasted into another app: the app cannot tell whether that paste finished.
