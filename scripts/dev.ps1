# Run the app in dev mode: edits in ui/src update live. For Rust changes, close and restart.
# Closing the app window (or Ctrl+C) also stops the Vite server started by this script.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$port = 1420
$old = $env:TAURI_CONFIG
$vite = $null

Push-Location $root
try {
    # Reuse the running Vite server if the port is already in use.
    if (-not (Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue)) {
        $vite = Start-Process npm.cmd -ArgumentList 'run', 'dev' -WorkingDirectory (Join-Path $root 'ui') -NoNewWindow -PassThru
    }

    # sfe-shell-host and sfe must sit next to the app.
    cargo build --workspace --exclude savvyfolder
    if ($LASTEXITCODE) { throw 'cargo build lỗi' }

    # The base config blocks all network connections, including Vite: this dev config clones the
    # base window and drops the block.
    $window = (Get-Content -Raw -Encoding UTF8 'src-tauri\tauri.conf.json' | ConvertFrom-Json).app.windows[0]
    $window.title += ' (dev)'
    $window.additionalBrowserArgs = "$($window.additionalBrowserArgs -split ' ' | Where-Object { $_ -like '--disable-features=*' })"
    $env:TAURI_CONFIG = @{
        build = @{ devUrl = "http://localhost:$port" }
        app = @{ windows = @($window); security = @{ csp = $null } }
    } | ConvertTo-Json -Depth 5 -Compress
    cargo run -p savvyfolder --no-default-features
}
finally {
    $env:TAURI_CONFIG = $old
    # npm spawns child processes, so terminate the whole process tree.
    if ($vite -and -not $vite.HasExited) { taskkill /T /F /PID $vite.Id | Out-Null }
    Pop-Location
}
