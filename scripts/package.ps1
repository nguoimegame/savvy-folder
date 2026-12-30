# Package the release into a zip with install/uninstall scripts, with no external tools.
# Run after `npm run build` (in ui) and `cargo build --release --workspace`.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\package'
$app = Join-Path $out 'SavvyFolder'
if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app | Out-Null
foreach ($exe in 'savvyfolder.exe', 'sfe-shell-host.exe', 'sfe.exe') {
    Copy-Item (Join-Path $root "target\release\$exe") $app
}
# A clean Windows machine has no Visual C++ runtime. Any .exe that depends on it will fail to
# run, so refuse to package it.
foreach ($exe in Get-ChildItem $app -Filter *.exe) {
    $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe.FullName))
    if ($text -match '(?i)(vcruntime|msvcp|concrt|vcomp)\d+[\w]*\.dll') { throw "$($exe.Name) còn cần $($Matches[0]). Xem build.rs của crates/shell và crates/cli." }
}
$version = [regex]::Match((Get-Content -Raw (Join-Path $root 'Cargo.toml')), '(?m)^version = "([\d.]+)"').Groups[1].Value
foreach ($exe in Get-ChildItem $app -Filter *.exe) {
    $info = $exe.VersionInfo
    if ($info.ProductName -ne 'SavvyFolder' -or $info.ProductVersion -ne $version) { throw "$($exe.Name) ghi [$($info.ProductName)] [$($info.ProductVersion)], cần [SavvyFolder] [$version]. Build lại bản release." }
}
Copy-Item -Recurse (Join-Path $root 'extensions') $app
Copy-Item (Join-Path $root 'LICENSE') $app
node (Join-Path $PSScriptRoot 'licenses.mjs') (Join-Path $app 'THIRD-PARTY-LICENSES.txt') | Out-Host
if ($LASTEXITCODE) { throw 'Không gom được giấy phép của thư viện' }
Copy-Item (Join-Path $PSScriptRoot 'install.ps1') $app
Copy-Item (Join-Path $PSScriptRoot 'uninstall.ps1') $app
$zip = Join-Path $out 'SavvyFolder.zip'
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $app -DestinationPath $zip
Write-Output $zip
