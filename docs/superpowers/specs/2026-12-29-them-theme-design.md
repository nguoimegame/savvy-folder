# Built-in themes (SYS-14)

2026-12-29. User request: "Add some themes for savvy folder". The choices below were made by Claude, as requested to decide the design independently.

**Goal:** choose from multiple color schemes directly in Settings → Appearance, without writing JSON files manually.

## Approach

| Approach | Pros | Cons |
|---|---|---|
| **Embed additional JSON files in the app (chosen)** | Reuses existing format, validator, and picker; always available | Adds reserved IDs |
| Copy sample files to `%APPDATA%` on install | Users can edit directly | App updates cannot update themes; users can delete them by mistake |
| Separate accent color picker | Many combinations | Hard to guarantee enough contrast; a different feature |

## Implementation

| Theme | ID | Style | Colors |
|---|---|---|---|
| Paper | `savvy-paper` | Light | Cream background, earthy brown accent |
| Sea | `savvy-sea` | Light | Pale blue background, blue accent |
| Peach blossom | `savvy-blossom` | Light | Pale pink background, deep pink accent |
| Midnight blue | `savvy-midnight` | Dark | Deep navy background, sky blue accent |
| Charcoal | `savvy-charcoal` | Dark | True black background for OLED displays, amber accent |
| Smoky violet | `savvy-violet` | Dark | Dark plum background, light violet accent |
| Spring | `savvy-spring` | Light | Young-leaf green background, green accent |
| Summer | `savvy-summer` | Light | Sunny yellow background, red-orange accent |
| Autumn | `savvy-autumn` | Dark | Wood brown background, maple orange accent |
| Winter | `savvy-winter` | Dark | Slate gray background, ice blue accent |

- The four seasons were added later, per the request: "Add 4 more themes for the 4 seasons: spring, summer, autumn, winter". Two light, two dark for balance; Autumn and Winter are dark because light versions would look too similar to Paper and Sea.
- The `savvy-` prefix avoids colliding with user-authored themes.
- Every theme passes the app's 4.5 contrast check. Secondary text on selected rows (`mute`/`sel`) and warnings (`vid`/`panel`) are also kept above 4.5 even though the validator does not enforce them.
- Names have English versions. The reserved ID list in the schema is derived directly from the embedded themes.

## Per-theme backdrop graphic

User added: "Each theme will have a different vector graphic".

| Theme | Graphic |
|---|---|
| Light | Curves |
| Dark | Water ripples |
| Paper | Paper airplane |
| Sea | Waves and sailboat |
| Peach blossom | Peach branch |
| Midnight blue | Moon and constellation |
| Charcoal | Crystal lattice |
| Smoky violet | Wisps of smoke |
| Spring | Young willow branch and swallows |
| Summer | Sun, clouds, and kite |
| Autumn | Falling maple leaves in the wind |
| Winter | Snowflakes and pine forest |

- SVG graphics are drawn in code in `ui/src/decor/Backdrop.tsx`, colored with `acc`. Previously every theme shared a single curved shape covering the whole window, which frosted glass mostly hid; the new graphic sits in the empty space of the tab bar, between the + button and the window controls. Opening many tabs narrows it down until it disappears, never running behind tab labels.
- Theme cards in Settings also display that graphic.
- Custom themes use the curves graphic. Graphics are not added to the theme file format: the format intentionally accepts colors only, so untrusted themes cannot inject anything into the UI.

## Non-goals

- Changing the light/dark pair used by "Match Windows": stays Light and Dark, since that would require a new setting and no one has asked for it.
- Changing the theme format: 18 colors are enough.
