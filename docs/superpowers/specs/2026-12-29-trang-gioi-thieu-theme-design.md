# Landing page: download first, try themes right on the page (SYS-17)

2026-12-29. The page in `site/` (SYS-12) was written before the `.exe` installer (SYS-16) and the 12 themes (SYS-14) existed, so it still tells visitors to build from source and does not mention themes.

## Approach

| Approach | Pros | Cons |
|---|---|---|
| **Keep identity, fix weak spots (chosen)** | Page stays consistent with the app; smaller diff | No brand-new visual identity |
| Redesign from scratch | More distinctive | Drops working parts, easy to drift from the app |

## Implementation

| Section | Approach |
|---|---|
| Hero | Two-line headline, primary button downloads `SavvyFolder-0.1.0-setup.exe` directly |
| Interactive search box | Add a tab strip with theme artwork and file-type icons |
| Themes | 12 miniature swatches; clicking changes the whole page's colors. Colors and artwork are copied into `site/themes.js`; the page's dark backdrop color is derived from the accent color |
| Comparison | Stack each task's two bars together, add a result column taken from README |
| Installation | Installer, SmartScreen warning, and SHA-256 on top; building from source sits inside a collapsible section |
| URL | `canonical` and share tags use `https://savvyfolder.com/`, since the github.io address now redirects there |

With scripts disabled, the theme section is hidden and the rest remains readable. When reduced motion is enabled, colors switch immediately without a transition.

## Non-goals

- Remembering the selected theme: this is a live preview; reloading returns to the system color scheme.
- Auto-detecting the latest release: that would require calling the GitHub API from the page. On a new release, update the version, size, and SHA-256 in `scripts/build-site.mjs`.
- Loading web fonts: the page fetches nothing from other servers.
