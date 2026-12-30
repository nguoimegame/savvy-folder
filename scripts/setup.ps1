# Build SavvyFolder-<version>-setup.exe from target\package\SavvyFolder. Run after
# scripts/package.ps1. First run downloads NSIS (2.4 MB) into target\tools and verifies its hash;
# nothing is installed into Windows. `-App Other-name` builds a test installer with its own name,
# shortcuts, and registry keys so it does not touch the installed version.
param([string]$App = 'SavvyFolder')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$payload = Join-Path $root 'target\package\SavvyFolder'
if (-not (Test-Path (Join-Path $payload 'savvyfolder.exe'))) { throw 'Chưa có target\package\SavvyFolder: chạy scripts/package.ps1 trước.' }

$tools = Join-Path $root 'target\tools'
$zip = Join-Path $tools 'nsis-3.13.zip'
$sha256 = 'BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8'
if (-not (Test-Path $zip)) {
    New-Item -ItemType Directory -Force $tools | Out-Null
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip' -OutFile $zip
}
if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $sha256) { throw "Mã băm của $zip không khớp." }
$nsis = Join-Path $tools 'nsis-3.13'
if (-not (Test-Path (Join-Path $nsis 'nsis-3.13\makensis.exe'))) { Expand-Archive $zip $nsis -Force }

$version = [regex]::Match((Get-Content -Raw (Join-Path $root 'Cargo.toml')), '(?m)^version = "([\d.]+)"').Groups[1].Value
$size = [math]::Ceiling((Get-ChildItem -Recurse -File $payload | Measure-Object Length -Sum).Sum / 1KB)
$out = Join-Path $root "target\package\$App-$version-setup.exe"
# Installer sidebar image: light theme green background and app icon, 2x the standard 164x314 for
# HiDPI displays.
Add-Type -AssemblyName System.Drawing
$icon = Join-Path $root 'src-tauri\icons\icon.ico'
$side = Join-Path $tools 'side.bmp'
$image = New-Object Drawing.Bitmap 328, 628, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
$draw = [Drawing.Graphics]::FromImage($image)
$area = New-Object Drawing.Rectangle 0, 0, 328, 628
$fill = New-Object Drawing.Drawing2D.LinearGradientBrush $area, ([Drawing.Color]::FromArgb(232, 243, 238)), ([Drawing.Color]::FromArgb(150, 196, 180)), 60
$draw.FillRectangle($fill, $area)
$draw.InterpolationMode = 'HighQualityBicubic'
# The 256 px frame in an .ico file is a PNG, which `Drawing.Icon` cannot read. Width 256 is
# stored as 0.
$ico = [IO.File]::ReadAllBytes($icon)
$entry = 0..([BitConverter]::ToUInt16($ico, 4) - 1) | ForEach-Object { 6 + 16 * $_ } | Where-Object { $ico[$_] -eq 0 } | Select-Object -First 1
$png = New-Object IO.MemoryStream $ico, ([BitConverter]::ToInt32($ico, $entry + 12)), ([BitConverter]::ToInt32($ico, $entry + 8))
$logo = [Drawing.Image]::FromStream($png)
$draw.DrawImage($logo, 84, 214, 160, 160)
$image.Save($side, [Drawing.Imaging.ImageFormat]::Bmp)
$draw.Dispose(); $image.Dispose()

$classes = if ($App -eq 'SavvyFolder') { 'Software\Classes' } else { "Software\$App\Classes" }
$profileName = if ($App -eq 'SavvyFolder') { 'app.savvyfolder' } else { "app.$App" }
& (Join-Path $nsis 'nsis-3.13\makensis.exe') /V2 /WX "/DAPP=$App" "/DCLASSES=$classes" "/DPROFILE=$profileName" "/DVERSION=$version" "/DPAYLOAD=$payload" "/DICON=$icon" "/DSIDE=$side" "/DOUT=$out" "/DSIZE_KB=$size" (Join-Path $PSScriptRoot 'setup.nsi') | Out-Host
if ($LASTEXITCODE) { throw 'Không tạo được file cài' }
Write-Output $out
