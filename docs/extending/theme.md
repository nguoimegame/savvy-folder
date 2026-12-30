# Writing a theme for SavvyFolder

A theme is a JSON file with 18 colors. No CSS, no images, no fonts. Line art on the tab strip is reserved for built-in themes; custom themes use a curved line graphic tinted with the `acc` color.

The app ships with 12 built-in themes in the repo's `themes/` folder; copying one and changing its `id`, `name`, and colors is the fastest way to start.

## Installation

Place the `.json` file in `%APPDATA%\SavvyFolder\themes\`. Switch back to the app window and the theme appears in **Settings → Appearance**. Edit the active file and switch back to the app, and colors update immediately. If a file is broken, the app keeps the current colors and reports the reason in Settings.

## Format

Schema: `theme.schema.json`. Complete example:

```json
{
  "id": "nau",
  "name": "Nâu",
  "appearance": "dark",
  "tokens": {
    "bg": "#1b1512",
    "panel": "#241c18",
    "surface": "#2a211c",
    "ink": "#f0e9e4",
    "mute": "#b8aaa0",
    "line": "#40342c",
    "hover": "#362b24",
    "sel": "#55402f",
    "acc": "#e0a96d",
    "onacc": "#2a1a0c",
    "folder": "#e3ae4c",
    "doc": "#7fb0f2",
    "img": "#cb9be4",
    "vid": "#f09078",
    "sheet": "#7cc992",
    "app": "#a3aeb0",
    "mark": "#5d4a12",
    "shadow": "#00000080"
  }
}
```

- `id`: unaccented letters, digits, `-`, `_`. Must not be `system`, `light`, `dark`, any other built-in theme ID (`savvy-paper`, `savvy-sea`, `savvy-blossom`, `savvy-midnight`, `savvy-charcoal`, `savvy-violet`, `savvy-spring`, `savvy-summer`, `savvy-autumn`, `savvy-winter`), or duplicate an already installed theme.
- `appearance`: `light` or `dark`; determines scrollbar and input styling.
- Colors: `#rrggbb` or `#rrggbbaa`. All 18 tokens are required, with no extra tokens.

## Meaning of the 18 tokens

| Token | Used for |
|---|---|
| `bg` | Window background |
| `panel` | Address bar, right pane, status bar, Settings panel |
| `surface` | File list and input field background |
| `ink` | Primary text |
| `mute` | Secondary text: dates, file types, hints |
| `line` | Dividers and borders |
| `hover` | Hovered row, loading placeholder |
| `sel` | Selected row |
| `acc` | Primary buttons, focus ring |
| `onacc` | Text on `acc` background |
| `folder` | Folder icons |
| `vid` | Video files; currently also used as the warning color |
| `shadow` | Drop shadow for floating panels |
| `doc`, `img`, `sheet`, `app`, `mark` | Reserved for file-type icons and search result highlighting in future versions |

## Contrast

The following text/background pairs must reach a contrast ratio of at least **4.5** (WCAG AA): `ink`/`surface`, `ink`/`panel`, `ink`/`sel`, `mute`/`surface`, `mute`/`panel`, `onacc`/`acc`. Translucent colors are composited over their background before calculation.

## Validation

```
sfe theme check <file.json> [--json]
```

Exit code 0 when valid, 1 on error; all errors are listed at once. This command catches using a built-in theme's `id`, but does not know about other themes you have installed.
