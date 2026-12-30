# Uninstall the installed build. Only remove files copied by the installer.
$ErrorActionPreference = 'Stop'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'SavvyFolder.lnk'
if (Test-Path $link) { Remove-Item -Force $link }
# Revert the default file explorer setting, if enabled.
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
    if ((Get-Item "$winE\command").GetValue('') -like '*savvyfolder.exe*') { Remove-Item -Recurse -Force $winE }
}
foreach ($name in 'savvyfolder.exe', 'sfe-shell-host.exe', 'sfe.exe', 'install.ps1', 'extensions', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'uninstall.ps1') {
    $path = Join-Path $PSScriptRoot $name
    if (Test-Path $path) { Remove-Item -Recurse -Force $path }
}
# Google and Microsoft sign-ins must not outlive the app; its other data stays.
$web = Join-Path $env:LOCALAPPDATA 'app.savvyfolder\web'
if (Test-Path $web) { Remove-Item -Recurse -Force $web }
if (-not (Get-ChildItem $PSScriptRoot)) { Remove-Item -Force $PSScriptRoot }
