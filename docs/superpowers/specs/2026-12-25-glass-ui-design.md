# Frosted glass UI with Material shapes

2026-12-25. Status: **approved**.

## Goal
The old UI was flat, icons were washed out, every row had an underline, and empty folders showed only text. Give the app more depth and visual appeal without hurting speed or readability.

## Approaches considered
| Approach | Pros | Cons |
|---|---|---|
| Frosted glass | Depth, room for vector line art | Higher GPU cost |
| Material | Clean, lightweight, clear feedback | Minimal decoration |
| **Hybrid (chosen by user)** | Glass materials with Material shapes and feedback | Requires discipline to avoid a muddled look |

## Rules
- **Glass** is only used for chrome: top bar, sidebar, details pane, footer, Settings. The file list, search results, and Space map use solid backgrounds for readability and fast scrolling.
- **Shapes:** pill-shaped buttons and inputs, 3 px gaps between panes with 12 px corner radius, rounded selected rows, file-type icons inside tinted tiles.
- **Vectors:** background curves; illustrations for empty folders, empty filter results, and errors.
- **Colors** are derived solely from the 18 theme colors, so user themes stay valid. No theme format changes.
- **Motion:** 150–250 ms, signaling state changes: opening Settings, switching the previewed file, changing folders, button hover and press. List rows have no animation while scrolling. When Windows disables animations, disable all motion; when transparency is off, use solid backgrounds.
- **Drives** at 90% full or above switch to the warning color.

## Non-goals
No changes to features, shortcuts, existing copy, or column layout. No new dependencies, no Rust changes.

## Preserved constraints
First row under 100 ms, scroll p95 at most 20 ms, idle RAM under 300 MB. Text-on-background contrast reaches 4.5. Row height stays 37 px (the scroll benchmark relies on this value).
