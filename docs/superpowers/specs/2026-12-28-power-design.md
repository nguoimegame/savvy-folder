# Batch 4: for power users

Date: 2026-12-28. The user asked to build everything without checking back; all choices below were made by Claude.

| Code | Approach |
|---|---|
| SYS-7 | Settings > Shortcuts: assign custom key bindings for common commands. The old shortcut for a rebound command stops working. |
| SYS-8 | Custom commands: name, program, and arguments supporting `{path}`, `{paths}`, `{dir}`. Launches the program directly without a shell, so file names cannot inject commands. Invoked from the command palette. |
| OPS-20 | "Paste to queue": copies sequentially with progress, Pause, and Cancel in the status bar; never overwrites (renames on collision); supports Ctrl Z. Regular paste still uses the Windows dialog. |
| VIEW-18 | Toggled in View, off by default: runs `git status` (with fsmonitor and hooks disabled), shows status dots on each item, and displays the branch name. Off by default because an untrusted repo can specify commands in its config. |
| OPS-21 | Convert format (JPG, PNG, BMP) and resize by longest edge using the Windows image decoder in a helper process; writes new files without overwriting originals. |
| VIEW-19 | "Column view": parent folder column on the left, current folder in the middle (with all actions), selected folder contents on the right. |

Out of scope: SYS-9 (SFTP, dedicated cloud drives) and SYS-10 (larger plugins), already marked "not worth doing yet".
