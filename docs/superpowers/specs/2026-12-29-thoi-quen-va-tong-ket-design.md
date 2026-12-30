# Rule suggestions from habits and folder roundup

Date: 2026-12-29. The user picked these two items from the suggested list; the choices below were made by Claude.

**Common:** runs locally on this machine. The app only proposes; rules are created and files are removed only when the user clicks. Deletes go through the Recycle Bin and can be undone.

| Code | Approach | Alternatives considered |
|---|---|---|
| OPS-26 | `moves.json` (OPS-25) also records the source folder and number of move **batches**. Same extension, same source, at least 3 batches within 90 days, and at least 3/4 of files going to one destination counts as a habit. Opening the source folder shows a "Suggested rules" button: inspect, edit the rule name, add "Name contains", create the rule, or "Don't suggest again". Created rules are standard OPS-23 rules. | Counting by file count (moving 10 files once would already count as a habit); auto-creating rules; guessing common words in file names (error-prone). |
| OPS-27 | "Round up this folder": four groups, each file placed in the first group that matches: installers (program already installed, or older than 30 days; `.exe` counts only when its name indicates an installer, since many `.exe` files are standalone apps), content duplicates, older document versions, and files unused for over 180 days. Downloads gets a dedicated button on the command bar. The first two groups are pre-selected. When deleting, skip any file that changed or whose kept copy is gone. | Opening the three existing dialogs one by one (user has to combine them); recomputing everything on click (re-reads every large file). |

## Out of scope

- Inspecting files in subfolders: "Find duplicate files" and Space map already cover whole trees.
- Claiming a file was "never opened": Windows may not record last-access times, in which case the app only reports download date and modified date.
