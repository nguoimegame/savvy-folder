# UI in every Windows language (SYS-15)

2026-12-29. User request: "Add multilingual support. Support all Windows languages". The choices below were made by Claude, per instructions to decide the design independently.

**Goal:** whoever uses Windows 11 in any language opens the app and sees that language immediately, without having to hunt for a setting.

**Scope of "all":** 88 languages Microsoft lists for Windows 11 ([list](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/available-language-packs-for-windows?view=windows-11)): 43 language packs and 45 Language Interface Packs (LIPs). Vietnamese and English were already included from SYS-13.

## Approach

| Option | Pros | Cons |
|---|---|---|
| **One JSON file per language, load only the active one (chosen)** | Keeps existing `t()` and Vietnamese keys; app startup stays fast; speakers can edit a single file | Adds many files to the repo |
| Use i18next or FormatJS | Built-in pluralization | Adds a dependency, requires rewriting 900 strings |
| Translate at runtime via an online service | No locale files needed | The app promises never to send anything over the network |

## Implementation

| Part | Implementation |
|---|---|
| Translation files | `ui/src/i18n/locales/<code>.json`, keyed by the Vietnamese string. Missing strings fall back to English |
| Regional variants | `fr-CA`, `es-MX`, `ca-valencia`, `sr-Cyrl-BA`, `en-GB` only store strings that differ from the base language |
| Plurals | Values can be `{ "one": …, "few": …, "other": … }`, selected via `Intl.PluralRules` using the first number in the string |
| Default | "Match Windows": matches language, script, then region; falls back to English if unmatched |
| Right-to-left | Arabic, Hebrew, Persian, Urdu, Uyghur: `dir="rtl"`; CSS uses logical properties; paths and space map stay left-to-right |
| Dates, times, numbers | Follow the selected language, using 0-9 digits |
| Rust strings | Keyed by template strings derived from `patterns` |
| Built-in viewers | Strings live in `extensions/_sdk/words/<code>.js`; `ctx.lang` holds the language code |

## Translation progress

As of 2026-12-29, all 88 languages are covered: Vietnamese and English are built into the app, and the other 86 are files in `locales/`. `ui/src/i18n/langs.ts` lists all 88; Settings only shows languages that have a file.

Four variants (`es-MX`, `fr-CA`, `ca-valencia`, `sr-Cyrl-BA`) are derived by rules from their base languages. Norwegian Nynorsk and Bosnian are also rule-derived, from Bokmål and Serbian Latin respectively.

## Out of scope

- Understanding natural-language search queries in the 86 new languages: that is a grammar parser, not UI copy. Name search and `ext:`, `size:` syntax work in all languages.
- Landing page, `sfe` CLI, and installer: not part of the app UI.
- Languages only available on Windows 10: the app requires Windows 11.

## Limitations

Translations are machine-generated and have not been reviewed by native speakers. Tests only verify complete coverage, placeholders, plural forms, and script validity.
