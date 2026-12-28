# Chạy app ở chế độ dev: sửa trong ui/src là app cập nhật ngay. Sửa Rust thì đóng app rồi chạy lại.
# Đóng cửa sổ app (hoặc Ctrl+C) thì Vite do script này mở cũng dừng.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$port = 1420
$old = $env:TAURI_CONFIG
$vite = $null

Push-Location $root
try {
    # Cổng đã có người nghe thì dùng luôn Vite đang chạy.
    if (-not (Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue)) {
        $vite = Start-Process npm.cmd -ArgumentList 'run', 'dev' -WorkingDirectory (Join-Path $root 'ui') -NoNewWindow -PassThru
    }

    # sfe-shell-host và sfe phải nằm cạnh app.
    cargo build --workspace --exclude smart-file-explorer
    if ($LASTEXITCODE) { throw 'cargo build lỗi' }

    # Cấu hình gốc chặn mọi kết nối mạng, kể cả tới Vite: bản dev này lấy nguyên cửa sổ gốc rồi bỏ phần chặn.
    $window = (Get-Content -Raw -Encoding UTF8 'src-tauri\tauri.conf.json' | ConvertFrom-Json).app.windows[0]
    $window.title += ' (dev)'
    $window.additionalBrowserArgs = "$($window.additionalBrowserArgs -split ' ' | Where-Object { $_ -like '--disable-features=*' })"
    $env:TAURI_CONFIG = @{
        build = @{ devUrl = "http://localhost:$port" }
        app = @{ windows = @($window); security = @{ csp = $null } }
    } | ConvertTo-Json -Depth 5 -Compress
    cargo run -p smart-file-explorer --no-default-features
}
finally {
    $env:TAURI_CONFIG = $old
    # npm sinh tiến trình con, nên dừng cả cây.
    if ($vite -and -not $vite.HasExited) { taskkill /T /F /PID $vite.Id | Out-Null }
    Pop-Location
}
