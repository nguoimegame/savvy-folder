# Cleanup and performance tools

Date: 2026-12-30. The user picked these five items after comparing SavvyFolder with CCleaner; the choices below were made by Claude.

| Code | Implementation |
|---|---|
| WIN-15 | "Free up space" gains one row per browser: Chrome, Edge, Firefox. Only rebuildable caches (`Cache`, `Code Cache`, `GPUCache`, shader caches, Firefox `cache2`) in every profile. A browser that is running is labelled and not preselected; files it holds are left and counted |
| VIEW-23 | "By type" button on the space map: size, share and largest extensions per file type for the viewed folder. Clicking a type filters the map. Totals come from the scanned tree, nothing is read again |
| WIN-16 | "Uninstall apps…": programs from the registry, largest first, with a name filter. Each button starts that program's own uninstaller. The list reloads when the window regains focus |
| FIND-12 | "Find blurry or dark pictures…", next to similar pictures. Nothing is preselected; deletes go to the Recycle Bin and can be undone |
| SYS-27 | "Optimize performance…": put background apps to sleep, and turn startup apps on or off |

## Choices

| Topic | Chosen | Rejected |
|---|---|---|
| Browser cookies, history, passwords, `Service Worker` data | Never touched: would sign users out or lose offline data | A checkbox for them |
| Uninstall | Run the registered uninstaller (`msiexec /X` for MSI). The UI sends a registry key name; Rust looks the command up again | Deleting program folders ourselves; silent mode, which skips the program's own questions |
| App size | `EstimatedSize` written by the installer; if missing, the install folder is measured | Measuring every folder (slow) |
| Blur | Variance of the Laplacian on a picture reduced to 512 px, taken from the sharpest tenth of its blocks, so a sharp subject on a soft background is not flagged | Whole-picture variance |
| Sleep | Windows efficiency mode (EcoQoS): documented and reversible | Suspending processes: freezes apps and can lose data. Idle priority, as Task Manager adds: processes started by a sleeping app inherit it and stay slow |
| Waking | The app in front is restored within a second; every app is restored when SavvyFolder exits | Permanent throttling |
| Startup apps | The same `StartupApproved` values Task Manager writes, so either can undo the other. Entries for all users need administrator rights and are read-only here | Deleting `Run` values |

Several windows are several processes: a named mutex lets only one of them manage sleeping apps.

## Non-goals

- Store apps: they have their own page in Windows Settings.
- Leftover files after uninstalling: guessing which ones belong to a program can delete user data.
- Services and scheduled tasks: need administrator rights, and turning off the wrong one breaks Windows.
- Promising a speed-up percentage: it depends on the machine, and we have not measured one.
- Brave, Opera and other browsers: add a row when someone asks.
