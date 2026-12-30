# Landing page in 12 languages (SYS-18)

2026-12-29. User request: "add multi-language support for this static page, supporting the 12 most popular languages". The choices below were made by Claude, as requested to decide the design independently.

**12 languages:** Vietnamese, English, Chinese (Simplified), Hindi, Spanish, Arabic, French, Portuguese (Brazil), Russian, Indonesian, German, Japanese. Chosen by speaker count with priority given to languages heavily used on the web: hence German and Japanese are included, while Bengali and Urdu are not yet.

## Approach

| Approach | Pros | Cons |
|---|---|---|
| **One static page per language, assembled from one template on Pages deploy (chosen)** | Search engines index each language; links share the exact language; readable and switchable with scripts disabled | Requires a build step |
| Single page with client-side script swapping text | No build step | Search engines only see Vietnamese; text flickers on load |
| 12 hand-written HTML files | No script needed | Every edit must be repeated 12 times |

## Implementation

| Part | Implementation |
|---|---|
| Template and strings | `site/template.html` and `site/i18n/<mã>.json` |
| Assembly | `node scripts/build-site.mjs` outputs `target/site`; `pages.yml` runs this exact command. Missing strings, invalid tags, or bad placeholders abort the build, leaving the old site intact |
| URLs | Vietnamese remains at root, other languages at `/en/`, `/ja/`…; each has its own `hreflang` and `canonical` |
| Language switcher | List at the top of the page, each language written in its own script |
| Different browser language | A single banner at the top in the visitor's language. Clicking or dismissing it prevents showing it again |
| Interactive search box | Sample files are translated per language. Languages with accents demonstrate accent-insensitive search (`отчет` matches `Отчёт`); languages without accents demonstrate matching two words in a name |
| Right-to-left | Arabic: `dir="rtl"`, CSS uses logical properties; commands, shortcuts, and comparison images remain left-to-right |
| Screenshots | `node scripts/shots.mjs` launches the release build in English with the English page's sample files, then retakes all images in `site/images` and `docs/images/app.png` |
| New releases | Only update `RELEASE` at the top of `scripts/build-site.mjs` |

## Non-goals

- Auto-redirecting based on browser language: Google crawls in English, so the Vietnamese root page could drop out of search results, and visitors could not return to the page they just opened.
- Capturing separate app screenshots for each language: all pages and the README share one English screenshot set.
- Translating the README and documentation on GitHub: links from the page still point to the Vietnamese versions.

## Limitations

Translations are machine-generated and have not been reviewed by native speakers. The build script only verifies string completeness and valid formatting.
