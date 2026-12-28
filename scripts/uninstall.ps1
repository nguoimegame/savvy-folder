# Gỡ bản đã cài. Chỉ xóa những gì trình cài đã chép vào.
$ErrorActionPreference = 'Stop'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Smart File Explorer.lnk'
if (Test-Path $link) { Remove-Item -Force $link }
# Gỡ việc đặt làm trình duyệt file mặc định, nếu đã bật.
$classes = 'HKCU:\Software\Classes'
foreach ($kind in 'Directory', 'Drive') {
    $shell = "$classes\$kind\shell"
    if (Test-Path "$shell\sfe") {
        Remove-Item -Recurse -Force "$shell\sfe"
        if ((Get-Item $shell).GetValue('') -eq 'sfe') { Remove-ItemProperty $shell -Name '(default)' }
    }
}
$winE = "$classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"
if (Test-Path "$winE\command") {
    if ((Get-Item "$winE\command").GetValue('') -like '*smart-file-explorer.exe*') { Remove-Item -Recurse -Force $winE }
}
foreach ($name in 'smart-file-explorer.exe', 'sfe-shell-host.exe', 'sfe.exe', 'install.ps1', 'extensions', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'uninstall.ps1') {
    $path = Join-Path $PSScriptRoot $name
    if (Test-Path $path) { Remove-Item -Recurse -Force $path }
}
if (-not (Get-ChildItem $PSScriptRoot)) { Remove-Item -Force $PSScriptRoot }
