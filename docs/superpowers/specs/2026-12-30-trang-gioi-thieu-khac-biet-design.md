# Landing page: lead with what File Explorer lacks

2026-12-30. Goal: a visitor sees within the first two screens which tools SavvyFolder has and File Explorer does not. Until now the page led with speed, and most of those tools were hidden in one-line summaries near the bottom.

| Code | Implementation |
|---|---|
| SYS-26 | New headline and dual-pane screenshot in the hero; a 13-row "File Explorer lacks" table; an interactive batch rename demo; real screenshots of quick look and the duplicate finder; all 12 languages updated |

## Design

- Headline, at the user's request: a new file explorer that looks better, is faster, more capable and smarter. The intro below shows it through what the visitor can do: open 100,000 files in under a quarter of a second (242 ms measured), see what fills the drive, rename in bulk, get move suggestions. Looks are left to the screenshot.
- Order: hero, table, batch rename, quick look and duplicates, space map, search, themes, speed, safety, everyday features, install. Speed is now supporting evidence instead of the headline.
- English is now the default language, at the root; Vietnamese moved to `/vi/` and `/en/` redirects to the root.
- The visual identity stays: app colors, app fonts, contour lines. In the table, the SavvyFolder column is one bright panel and File Explorer stays on the page background.
- The table is honest in both directions. Where File Explorer does part of a job (numbering when renaming, a preview pane), the cell says so; the line below lists what SavvyFolder does not replace.
- The rename demo follows `ui/src/ops/renamePlan.ts` (`{name}`, `{date}`, `{n}`, extension kept). If the app syntax changes, update `site/main.js` too.
- Motion only where it explains something, once, when it comes into view: the light/dark line swings to show it can be dragged, new names are written in row by row, and the speed bars race at the measured ratio. Sections do not fade in. With reduced motion, everything is simply in its final state.
- The speed table keeps only the four heavy jobs (search, first ZIP open, sorting, 100,000 files), at the user's request. The heading names that scope, and the link below it leads to the full results in the README, including where File Explorer wins.
- Everything claimed is in release 0.2.0, the version the page offers for download. Screenshots come from that build through `scripts/shots.mjs`.

## Checked against File Explorer

Based on general knowledge of Windows 11 File Explorer and two roundups of its 2026 changes ([Windows Latest](https://www.windowslatest.com/2026/12/21/windows-11s-file-explorer-quietly-changed-in-15-ways-this-year-and-the-best-one-is-a-middle-click-trick-i-found-by-accident/), [Pureinfotech](https://pureinfotech.com/windows-11-file-explorer-changes-2026/)); neither reports any of these tools being added. Not checked row by row on a running File Explorer. Recheck when Windows gets a major update.

## Non-goals

- Cloud websites in the main pane (SYS-24, SYS-25): merged after 0.2.0, so visitors would not find them in the download. Add them with the next release.
- Listing text search inside images as missing from File Explorer: Windows offers it on Copilot+ PCs.
- Listing accent-insensitive search as missing: Windows Search can ignore accents in indexed folders.
- Git status in the table: Windows has an optional Git integration for File Explorer.
- Comparing with other third-party file managers: different audience, and harder to keep accurate.
