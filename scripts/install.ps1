# Cài cho người dùng hiện tại, không cần quyền quản trị.
param(
    [string]$Destination = (Join-Path $env:LOCALAPPDATA 'Programs\SmartFileExplorer'),
    [switch]$NoShortcut
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Destination | Out-Null
Copy-Item -Recurse -Force (Join-Path $PSScriptRoot '*') $Destination
if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Smart File Explorer.lnk'))
    $link.TargetPath = Join-Path $Destination 'smart-file-explorer.exe'
    $link.Save()
}
Write-Output "Đã cài vào $Destination"
