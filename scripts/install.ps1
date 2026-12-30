# Install for the current user without administrator privileges.
param(
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\SavvyFolder'),
    [switch]$NoShortcut
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Destination | Out-Null
Copy-Item -Recurse -Force (Join-Path $PSScriptRoot '*') $Destination
if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'SavvyFolder.lnk'))
    $link.TargetPath = Join-Path $Destination 'savvyfolder.exe'
    $link.Save()
}
Write-Output "Đã cài vào $Destination"
