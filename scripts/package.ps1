# Đóng gói bản release thành một file zip kèm trình cài và gỡ, không cần công cụ ngoài.
# Chạy sau `npm run build` (trong ui) và `cargo build --release --workspace`.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root 'target\package'
$app = Join-Path $out 'SmartFileExplorer'
if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app | Out-Null
foreach ($exe in 'smart-file-explorer.exe', 'sfe-shell-host.exe', 'sfe.exe') {
    Copy-Item (Join-Path $root "target\release\$exe") $app
}
Copy-Item -Recurse (Join-Path $root 'extensions') $app
Copy-Item (Join-Path $root 'LICENSE') $app
node (Join-Path $PSScriptRoot 'licenses.mjs') (Join-Path $app 'THIRD-PARTY-LICENSES.txt') | Out-Host
if ($LASTEXITCODE) { throw 'Không gom được giấy phép của thư viện' }
Copy-Item (Join-Path $PSScriptRoot 'install.ps1') $app
Copy-Item (Join-Path $PSScriptRoot 'uninstall.ps1') $app
$zip = Join-Path $out 'SmartFileExplorer.zip'
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $app -DestinationPath $zip
Write-Output $zip
