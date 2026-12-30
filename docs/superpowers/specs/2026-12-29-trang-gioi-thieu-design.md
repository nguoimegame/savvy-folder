# Landing page on GitHub Pages

2026-12-29. Goal: Windows 11 users open the page, immediately see where SavvyFolder beats File Explorer, then head to GitHub or build it themselves.

| Code | Implementation |
|---|---|
| SYS-12 | Static page in `site/` (plain HTML, CSS, JS), `.github/workflows/pages.yml` deploys only this folder to Pages |

## Design

- Looks like the app: colors from `themes/*.json`, background texture from `Backdrop.tsx`, Segoe UI Variable font. Follows Windows light/dark mode.
- Section order: app screenshot with light/dark slider, interactive search box, space map, comparison with File Explorer, safety, other features, how to install.
- The interactive search box is a JS simulation over 22 sample files, matching the syntax in `crates/core/src/search/query.rs`. If the app syntax changes, update this too.
- Screenshots are taken from the release build with sample files. Benchmarks come from the README, including rows where File Explorer wins. If re-measured, update both places.
- Loads nothing from external servers: no external fonts, no analytics.

## Alternatives considered

- Pages from `/docs` on `main`: needs no workflow, but would publish specs and plans to the web.
- Build with Vite or a static site generator: adds a build step for a single page.

## Out of scope

- App download button: no public release yet.
- English version of the page: not built yet.
- Custom domain: not purchased yet.

## Publishing

Pages was enabled on 2026-12-29 with Source set to GitHub Actions. Whenever `site/` changes on `main`, the `pages` workflow redeploys automatically; it can also be run manually from the Actions tab.

Private repos can still publish, but the page itself is publicly accessible. While the repo remains private, GitHub links on the page return 404 to outsiders.

URL: `https://nguoimegame.github.io/savvy-folder/`.
