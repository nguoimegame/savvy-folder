# Windows Sandbox only. Sandbox maps WebView2 files from the host but takes the registry from the
# base image, so versions can mismatch and the app reports WebView2 missing. Rewrite the Sandbox
# registry to match the version on disk.
$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount') { throw 'Script này chỉ chạy trong Windows Sandbox.' }
$app = "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application"
$found = Get-ChildItem -Directory $app | Where-Object { Test-Path "$($_.FullName)\EBWebView\x64\EmbeddedBrowserWebView.dll" } |
    Sort-Object { [version]$_.Name } | Select-Object -Last 1
if (-not $found) { throw "Không có WebView2 nào trong $app. Cài từ https://developer.microsoft.com/microsoft-edge/webview2" }
$key = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate'
$id = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
Set-ItemProperty -LiteralPath "$key\Clients\$id" -Name pv -Value $found.Name
Set-ItemProperty -LiteralPath "$key\ClientState\$id" -Name pv -Value $found.Name
Set-ItemProperty -LiteralPath "$key\ClientState\$id" -Name EBWebView -Value $found.FullName
Write-Host "XONG: WebView2 $($found.Name)" -ForegroundColor Green
