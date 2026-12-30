# Contributing to SavvyFolder

Thanks for helping. Issues and pull requests are welcome in Vietnamese or English.

## Bugs and ideas

- Open an [issue](https://github.com/nguoimegame/savvy-folder/issues) using a template. Remove private file names and paths from screenshots first.
- Security problems: **do not open an issue**, see [SECURITY.md](SECURITY.md).
- For a large feature, open an issue to discuss it before writing code.

## Good places to start

- **Fix a translation.** All languages except Vietnamese and English are machine-translated. Edit `ui/src/i18n/locales/<code>.json`: keep the Vietnamese keys and change only the translations.
- **Write a theme:** [guide](docs/extending/theme.md).
- **Write a file viewer:** [guide](docs/extending/viewer.md).

## Code

1. Install the tools and run the dev build as described in the [README](README.md#development). You need Windows 11.
2. Read the [architecture notes](docs/architecture.md): what each part holds and where to add a feature.
3. Branch from `main`: `feat/<name>`, `fix/<name>` or `docs/<name>`.
4. Add tests when behaviour changes. Keep each pull request to one topic.
5. Run all three before opening a pull request:

```powershell
npm --prefix ui run build
```

```powershell
npm --prefix ui test -- --run
```

```powershell
cargo test --workspace --locked
```

Feature codes such as `NAV-21` come from [docs/feature-tracking.md](docs/feature-tracking.md). You do not need one to send a pull request; the maintainer will add it.

Write code comments and documentation in English.

Interface text is written in Vietnamese in the code, with English in `ui/src/i18n/en.ts`. If you don't write Vietnamese, say so in the pull request and we will help.

New dependencies must have a license compatible with GPL-3.0.

## License

You keep the copyright to your work. By opening a pull request you agree to release it under [GPL-3.0-only](LICENSE) and confirm that you have the right to do so.

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
