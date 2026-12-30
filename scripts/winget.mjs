// Generate winget manifests for the current release in target/winget from the version and SHA-256
// in build-site.mjs. Run: node scripts/winget.mjs, then `winget validate target/winget/<version>`.
// Submission guide: docs/releasing.md.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const release = readFileSync(join(root, "scripts", "build-site.mjs"), "utf8").match(/RELEASE = \{ version: "([\d.]+)".*sha: "([0-9a-f]{64})"/);
if (!release) throw new Error("Không đọc được RELEASE trong build-site.mjs");
const [, version, sha] = release;
const ID = "nguoimegame.SavvyFolder";
const REPO = "https://github.com/nguoimegame/savvy-folder";
const TAG = `savvyfolder-${version}`;

const file = (type, body) => `# yaml-language-server: $schema=https://aka.ms/winget-manifest.${type}.1.28.0.schema.json

PackageIdentifier: ${ID}
PackageVersion: ${version}
${body.trim()}
ManifestType: ${type}
ManifestVersion: 1.28.0
`;

const files = {
  [`${ID}.yaml`]: file("version", "DefaultLocale: en-US"),
  // Exit codes from scripts/setup.nsi: 2 means app is running, 3 means Windows older than 11.
  [`${ID}.installer.yaml`]: file("installer", `
Platform:
- Windows.Desktop
MinimumOSVersion: 10.0.22000.0
InstallerType: nullsoft
Scope: user
UpgradeBehavior: install
ProductCode: SavvyFolder
ExpectedReturnCodes:
- InstallerReturnCode: 2
  ReturnResponse: packageInUse
- InstallerReturnCode: 3
  ReturnResponse: systemNotSupported
Dependencies:
  PackageDependencies:
  - PackageIdentifier: Microsoft.EdgeWebView2Runtime
Installers:
- Architecture: x64
  InstallerUrl: ${REPO}/releases/download/${TAG}/SavvyFolder-${version}-setup.exe
  InstallerSha256: ${sha.toUpperCase()}`),
  [`${ID}.locale.en-US.yaml`]: file("defaultLocale", `
PackageLocale: en-US
Publisher: nguoimegame
PublisherUrl: https://github.com/nguoimegame
PublisherSupportUrl: ${REPO}/issues
PackageName: SavvyFolder
PackageUrl: https://savvyfolder.com
License: GPL-3.0-only
LicenseUrl: ${REPO}/blob/main/LICENSE
Copyright: Copyright (C) 2026 nguoimegame
ShortDescription: A file explorer for Windows 11, built for large folders and fast search.
Description: SavvyFolder aims to replace the File Explorer window for everyday use. Large folders open fast, search ignores accents, and mistakes can be undone. It has tabs, dual pane, ZIP browsing, previews and a map of what takes up disk space.
Moniker: savvyfolder
Tags:
- explorer
- file-explorer
- file-manager
- rust
- tauri
ReleaseNotesUrl: ${REPO}/releases/tag/${TAG}`),
};
const out = join(root, "target", "winget", version);
mkdirSync(out, { recursive: true });
for (const [name, text] of Object.entries(files)) writeFileSync(join(out, name), text);
console.log(out);
