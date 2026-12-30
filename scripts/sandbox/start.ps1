# Launch Windows Sandbox to test the installer on a clean machine. Guide: docs/gates/may-sach.md.
# Default: download the published release in Sandbox's browser, like a real user.
# Test an unreleased local build: -Setup target\package\SavvyFolder-<version>-setup.exe
param([string]$Setup, [switch]$NoLaunch)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
# Query the feature state instead of searching for the .exe: its path varies by Windows version.
# 1 means enabled.
if (-not $NoLaunch -and (Get-CimInstance Win32_OptionalFeature -Filter "Name='Containers-DisposableClientVM'").InstallState -ne 1) {
    throw 'Máy chưa bật Windows Sandbox. Xem mục Chuẩn bị trong docs/gates/may-sach.md.'
}

$in = Join-Path $root 'target\sandbox\in'
$out = Join-Path $root 'target\sandbox\out'
if (Test-Path $in) { Remove-Item -Recurse -Force $in }
New-Item -ItemType Directory -Force $in, $out | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'check.ps1'), (Join-Path $PSScriptRoot 'fix-webview.ps1') $in

# Release version and SHA-256 are stored in one place: scripts/build-site.mjs.
$site = Get-Content -Raw -Encoding UTF8 (Join-Path $root 'scripts\build-site.mjs')
if ($site -notmatch 'version: "([^"]+)".*?sha: "([0-9a-f]{64})"') { throw 'Không đọc được bản phát hành trong scripts/build-site.mjs' }
$expect = @{ version = $Matches[1]; sha = $Matches[2]; local = $false }
if ($Setup) {
    $file = Get-Item $Setup
    if ($file.Name -notmatch '^SavvyFolder-(.+)-setup\.exe$') { throw 'Tên file cài phải có dạng SavvyFolder-<bản>-setup.exe' }
    $expect = @{ version = $Matches[1]; sha = (Get-FileHash $file).Hash.ToLower(); local = $true }
    Copy-Item $file $in
}
$expect | ConvertTo-Json | Set-Content -Encoding UTF8 (Join-Path $in 'expect.json')

$esc = { param($s) [Security.SecurityElement]::Escape($s) }
$wsb = Join-Path $root 'target\sandbox\savvyfolder.wsb'
@"
<Configuration>
  <MemoryInMB>4096</MemoryInMB>
  <MappedFolders>
    <MappedFolder><HostFolder>$(& $esc $in)</HostFolder><SandboxFolder>C:\thu\in</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>$(& $esc $out)</HostFolder><SandboxFolder>C:\thu\out</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
  <LogonCommand><Command>cmd.exe /c start powershell.exe -NoExit -ExecutionPolicy Bypass -File C:\thu\in\check.ps1</Command></LogonCommand>
</Configuration>
"@ | Set-Content -Encoding UTF8 $wsb
Write-Output "Cấu hình: $wsb"
Write-Output "Báo cáo sẽ nằm ở: $out"
if (-not $NoLaunch) { Start-Process $wsb }
