# Releasing

## Publishing a new release

1. Bump the version in `Cargo.toml`, `src-tauri/tauri.conf.json`, the **Status** line and the `gh attestation verify` command in the README, and `.github/ISSUE_TEMPLATE/bug.yml`. Merge into `main`.
2. Push tag `savvyfolder-<version>` on that exact commit. The `release` workflow builds the installer on GitHub's runner and creates a **draft** release with SHA-256 hashes.
3. Download the file from the draft release and test on a clean machine: `scripts/sandbox/start.ps1 -Setup <file>` ([guide](gates/may-sach.md)).
4. Write release notes and publish.
5. Update `RELEASE` in `scripts/build-site.mjs` (version, size in MB, SHA-256) and merge. The website updates the download button, and `latest.json` notifies users who enabled update checks; their app verifies the installer against this SHA-256, so a wrong hash blocks updating. **Do this after step 4**, otherwise the site points to a file that does not exist yet.
6. Submit the winget package (below).

Running the `release` workflow manually only produces a build artifact for testing and does not create a release.

Anyone who downloads the file can verify it was built from the source code in this repo:

```powershell
gh attestation verify SavvyFolder-1.1.0-setup.exe -R nguoimegame/savvy-folder
```

Versions 0.1.0 and 0.1.1 were built on a personal machine, so they do not have this attestation.

## winget

```powershell
node scripts/winget.mjs
winget validate target/winget/1.1.0
```

Copy that folder into `manifests/n/nguoimegame/SavvyFolder/<version>` in a fork of [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) and open a PR. The first time, Microsoft asks the account owner to sign a CLA. Submit only after the installer is publicly released.

## Code signing

Not signed yet. The chosen path is [SignPath Foundation](https://signpath.org), which is free for open source projects.

| SignPath requirement | Current status |
|---|---|
| Open license, no closed components | GPL-3.0-only |
| Released, with a project website | Yes |
| Automated, verifiable builds from source | `release` workflow |
| Every `.exe` has the same name and version | Checked by `scripts/package.ps1` |
| Main page has a "Code signing policy" section | In README; does not name SignPath yet pending approval |
| Two-factor authentication enabled for GitHub and SignPath | Repo owner handles this |
| Maintainer manually approves each signing request | Repo owner handles this |

Apply at [signpath.org/apply](https://signpath.org/apply). Once approved:

- Add a signing step to `release.yml`: sign the three `.exe` files before packaging, then sign the installer. Provenance attestation and SHA-256 must be computed **after** signing.
- Add the sentence SignPath requires to the README: "Free code signing provided by SignPath.io, certificate by SignPath Foundation".

The signature displays SignPath Foundation, not the author's name. Even after signing, SmartScreen may still warn initially.
