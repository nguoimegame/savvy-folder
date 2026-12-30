# Run inside Windows Sandbox: walk through test steps, auto-check what is possible, and write a
# report. Do not run on a real machine because it uninstalls the app. `-Dry` tests this script
# itself: auto-answers prompts without creating sample files.
param([switch]$Dry)
$ErrorActionPreference = 'Stop'
if (-not $Dry -and $env:USERNAME -ne 'WDAGUtilityAccount') { throw 'Script này chỉ chạy trong Windows Sandbox.' }
[Console]::OutputEncoding = [Text.Encoding]::UTF8
# The default console font in Sandbox may lack Vietnamese glyphs. Continue even if switching fails.
try {
    Add-Type -Namespace Thu -Name Phong -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct Info { public uint Size; public uint Index; public short X; public short Y; public int Family; public int Weight; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Name; }
[DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int id);
[DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool SetCurrentConsoleFontEx(IntPtr h, bool max, ref Info i);
[DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool GetCurrentConsoleFontEx(IntPtr h, bool max, ref Info i);
public static string Set(string name, short height) {
    var i = new Info(); i.Size = (uint)Marshal.SizeOf(typeof(Info)); i.Y = height; i.Family = 54; i.Weight = 400; i.Name = name;
    SetCurrentConsoleFontEx(GetStdHandle(-11), false, ref i);
    GetCurrentConsoleFontEx(GetStdHandle(-11), false, ref i);
    return i.Name;
}
'@
    $font = [Thu.Phong]::Set('Consolas', 20)
} catch { $font = "lỗi: $($_.Exception.Message)" }

$expect = Get-Content -Raw -Encoding UTF8 (Join-Path $PSScriptRoot 'expect.json') | ConvertFrom-Json
$setupName = "SavvyFolder-$($expect.version)-setup.exe"
$dir = Join-Path $env:LOCALAPPDATA 'Programs\SavvyFolder'
$exe = Join-Path $dir 'savvyfolder.exe'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'SavvyFolder.lnk'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SavvyFolder'
$classes = 'HKCU:\Software\Classes'
$winE = "$classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"
$report = Join-Path (Join-Path (Split-Path $PSScriptRoot) 'out') ("may-sach-{0}-{1:yyyyMMdd-HHmm}.md" -f $expect.version, (Get-Date))
$started = Get-Date
$rows = New-Object System.Collections.Generic.List[object]

# Flush after every line so closing Sandbox early still leaves a report.
function Add-Row($group, $what, $result, $note) {
    $rows.Add([pscustomobject]@{ group = $group; what = $what; result = $result; note = "$note" })
    $color = @{ 'Đạt' = 'Green'; 'Hỏng' = 'Red' }[$result]
    if (-not $color) { $color = 'Yellow' }
    Write-Host ("  [{0}] {1} {2}" -f $result, $what, $note) -ForegroundColor $color
    $text = @("# Thử trên máy sạch: SavvyFolder $($expect.version)", '', "Bắt đầu $($started.ToString('yyyy-MM-dd HH:mm')), Windows Sandbox.", '')
    $text += "Đạt $(@($rows | Where-Object result -eq 'Đạt').Count), hỏng $(@($rows | Where-Object result -eq 'Hỏng').Count), khác $(@($rows | Where-Object { $_.result -notin 'Đạt', 'Hỏng' }).Count)."
    $text += '', '| Phần | Kiểm | Kết quả | Ghi chú |', '|---|---|---|---|'
    $text += $rows | ForEach-Object { "| $($_.group) | $($_.what) | $($_.result) | $($_.note -replace '\|', '\|' -replace '\r?\n', ' ') |" }
    $text | Set-Content -Encoding UTF8 $report
}
function Test-Row($group, $what, [scriptblock]$check) {
    try { $ok = & $check; $note = '' } catch { $ok = $false; $note = $_.Exception.Message }
    Add-Row $group $what $(if ($ok) { 'Đạt' } else { 'Hỏng' }) $note
}
function Wait-User($text) {
    Write-Host "`n$text" -ForegroundColor Cyan
    if (-not $Dry) { Read-Host 'Xong thì bấm Enter' | Out-Null }
}
function Ask($group, $what) {
    if ($Dry) { Add-Row $group $what 'Bỏ qua' ''; return }
    do { $a = (Read-Host "  $what  [c = có, k = không, b = bỏ qua]").Trim().ToLower() } until ($a -in 'c', 'k', 'b')
    $note = if ($a -eq 'k') { Read-Host '  Ghi chú: thấy gì' } else { '' }
    Add-Row $group $what @{ c = 'Đạt'; k = 'Hỏng'; b = 'Bỏ qua' }[$a] $note
}
# Default value of a registry key; returns $null if the key does not exist.
function Get-Default($key) { if (Test-Path -LiteralPath $key) { (Get-Item -LiteralPath $key).GetValue('') } }
# Verify the file exists: the registry may still reference a build no longer on disk.
function Get-WebView2 {
    foreach ($root in 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate', 'HKCU:\Software\Microsoft\EdgeUpdate') {
        $key = "$root\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
        if (-not (Test-Path -LiteralPath $key)) { continue }
        $at = (Get-Item -LiteralPath $key).GetValue('EBWebView')
        if ($at -and (Test-Path -LiteralPath "$at\EBWebView\x64\EmbeddedBrowserWebView.dll")) { return Split-Path $at -Leaf }
    }
}

Write-Host "Thử SavvyFolder $($expect.version) trên máy sạch, khoảng 15 phút. Báo cáo: $report" -ForegroundColor Cyan

# 1. Machine before installation
$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Add-Row 'Máy' 'Bản Windows' 'Ghi nhận' "$($os.DisplayVersion), build $($os.CurrentBuild).$($os.UBR), $((Get-UICulture).Name)"
Test-Row 'Máy' 'Chưa có SavvyFolder' { -not (Test-Path $dir) -and -not (Test-Path $uninstall) }
$webview = Get-WebView2
if (-not $webview -and -not $Dry) {
    # Sandbox-specific issue, not an app bug: fix it, continue testing, and note it in the report.
    & (Join-Path $PSScriptRoot 'fix-webview.ps1')
    $webview = Get-WebView2
    if ($webview) { Add-Row 'Máy' 'WebView2 của Sandbox bị lệch phiên bản' 'Ghi nhận' 'đã chữa bằng fix-webview.ps1' }
}
Add-Row 'Máy' 'WebView2 dùng được' $(if ($webview) { 'Đạt' } else { 'Hỏng' }) $(if ($webview) { $webview } else { 'Không thấy file WebView2, app cần nó để chạy' })

# Sample files: accented names, subfolders, ZIP, and various types for previewing.
$sample = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Thử SavvyFolder'
if (-not $Dry) {
    New-Item -ItemType Directory -Force "$sample\Hợp đồng 2026\Bản cũ", "$sample\Để xóa" | Out-Null
    Set-Content -Encoding UTF8 "$sample\Kế hoạch quý 1.md" "# Kế hoạch`n`n- Việc một`n- Việc hai"
    Set-Content -Encoding UTF8 "$sample\Số liệu.csv" "Tên,Số`nAn,10`nBình,20"
    Set-Content -Encoding UTF8 "$sample\cau-hinh.json" '{ "ten": "thử", "so": [1, 2, 3] }'
    Set-Content -Encoding UTF8 "$sample\Hợp đồng 2026\Bản cũ\Kế hoạch cũ.txt" 'Nội dung cũ'
    Set-Content -Encoding UTF8 "$sample\Để xóa\xóa tôi.txt" 'xóa'
    Copy-Item "$env:SystemRoot\Web\Wallpaper\Windows\img0.jpg" "$sample\Ảnh nền.jpg" -ErrorAction SilentlyContinue
    Compress-Archive -Force -Path "$sample\Hợp đồng 2026" -DestinationPath "$sample\Lưu trữ.zip"
}

# 2. Download and install
if ($expect.local) {
    Wait-User "CÀI: mở C:\thu\in, bấm đúp $setupName, cài tới hết và để app tự mở."
    $setup = Join-Path $PSScriptRoot $setupName
} else {
    Wait-User "TẢI VÀ CÀI: mở Edge, vào savvyfolder.com, bấm nút tải. Bấm đúp $setupName, cài tới hết và để app tự mở."
    $setup = Join-Path $env:USERPROFILE "Downloads\$setupName"
}
# Subsequent checks are meaningless before install, so wait until the app is present.
while (-not $Dry -and -not (Test-Path $exe)) { Wait-User "CHƯA THẤY APP trong $dir. Cài xong rồi hãy bấm Enter." }
Test-Row 'Tải' 'File cài đúng mã SHA-256' {
    if (-not (Test-Path -LiteralPath $setup)) { throw "Không thấy $setup" }
    (Get-FileHash -LiteralPath $setup).Hash -eq $expect.sha
}
if (-not $expect.local) {
    $marks = if (Test-Path -LiteralPath $setup) { (Get-Item -LiteralPath $setup -Stream * | Where-Object Stream -ne ':$DATA').Stream -join ', ' }
    Add-Row 'Tải' 'Dấu Windows gắn vào file tải về' 'Ghi nhận' $(if ($marks) { $marks } else { 'không có' })
    Ask 'Tải' 'Nút tải trên trang chạy đúng?'
}
if (Test-Path -LiteralPath $setup) { Add-Row 'Tải' 'Chữ ký số' 'Ghi nhận' (Get-AuthenticodeSignature -LiteralPath $setup).Status }
$smart = if ($Dry) { '' } else { Read-Host '  Edge hay SmartScreen có cảnh báo gì, phải bấm mấy lần để qua? (trống = không có)' }
Add-Row 'Tải' 'Cảnh báo của Windows' 'Ghi nhận' $(if ($smart) { $smart } else { 'không có' })
# Sandbox disables UAC (EnableLUA = 0), so the elevation prompt never appears; asking here proves
# nothing.
if ((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA -eq 0) {
    Add-Row 'Cài' 'Hộp xin quyền quản trị (UAC)' 'Bỏ qua' 'máy này tắt UAC'
} else { Ask 'Cài' 'Trình cài chạy thẳng, KHÔNG hỏi quyền quản trị (đúng = c)?' }
foreach ($name in 'savvyfolder.exe', 'sfe-shell-host.exe', 'sfe.exe', 'uninstall.exe', 'LICENSE', 'THIRD-PARTY-LICENSES.txt', 'extensions\text\manifest.json') {
    Test-Row 'Cài' "Có $name" { Test-Path (Join-Path $dir $name) }
}
Test-Row 'Cài' 'Lối tắt trong Start trỏ đúng app' { (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath -eq $exe }
Test-Row 'Cài' 'Mục gỡ ghi đúng phiên bản' { (Get-ItemProperty $uninstall).DisplayVersion -eq $expect.version }

# 3. Open and use
while (-not $Dry -and -not (Get-Process savvyfolder -ErrorAction SilentlyContinue)) {
    Wait-User 'APP CHƯA CHẠY. Mở SavvyFolder từ menu Start. App báo lỗi thì chụp màn hình rồi dừng ở đây.'
}
Test-Row 'Mở' 'App đang chạy, có cửa sổ và phản hồi' { [bool](Get-Process savvyfolder | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Responding }) }
Ask 'Mở' 'Giao diện hiện đủ, không trắng màn hình?'
Add-Row 'Mở' 'Ngôn ngữ Windows ưu tiên' 'Ghi nhận' ((Get-WinUserLanguageList).LanguageTag -join ', ')
Ask 'Mở' "Lần mở đầu, giao diện là ngôn ngữ đầu tiên trong danh sách: $((Get-WinUserLanguageList)[0].LanguageTag)?"
Wait-User "DÙNG THỬ: trong app, mở Documents > Thử SavvyFolder."
Ask 'Dùng' 'Danh sách hiện đủ, tên có dấu không lỗi?'
Ask 'Dùng' 'Ctrl K, gõ "ke hoach" (không dấu): ra cả file .md và file .txt trong thư mục con?'
Ask 'Dùng' 'Chọn từng file .md, .csv, .json, ảnh: khung bên phải xem trước được?'
Ask 'Dùng' 'Mở "Lưu trữ.zip" như thư mục, thấy file bên trong?'
Ask 'Dùng' 'Bấm chuột phải vào một file: menu hiện nhanh, có lệnh của Windows?'
Ask 'Dùng' 'Xóa thư mục "Để xóa" rồi Ctrl Z: thư mục trở lại?'
Ask 'Dùng' 'Đổi tên một file rồi Ctrl Z: tên cũ trở lại?'
Test-Row 'Dùng' 'File mẫu vẫn còn nguyên sau khi hoàn tác' { (Test-Path -LiteralPath "$sample\Để xóa\xóa tôi.txt") -and (Test-Path -LiteralPath "$sample\Kế hoạch quý 1.md") }
$old = @(Get-Process savvyfolder -ErrorAction SilentlyContinue).Id
Wait-User 'ĐÓNG VÀ MỞ LẠI: đóng app, mở lại từ menu Start.'
while (-not $Dry -and (Get-Process savvyfolder -ErrorAction SilentlyContinue | Where-Object Id -in $old)) { Wait-User 'APP CŨ VẪN CHẠY. Đóng hẳn cửa sổ SavvyFolder rồi mở lại từ Start.' }
Ask 'Mở' 'Mở lại từ Start được?'

# 4. Set as default
Wait-User 'ĐẶT MẶC ĐỊNH: trong Cài đặt của app, bật dùng SavvyFolder làm mặc định cho thư mục và Win E.'
foreach ($kind in 'Directory', 'Drive') {
    Test-Row 'Mặc định' "$kind mở bằng SavvyFolder (registry)" { (Get-Default "$classes\$kind\shell") -eq 'sfe' -and (Get-Default "$classes\$kind\shell\sfe\command") -eq "`"$exe`" --open `"%1`"" }
}
Test-Row 'Mặc định' 'Win E mở SavvyFolder (registry)' { (Get-Default "$winE\command") -eq "`"$exe`"" }
Ask 'Mặc định' 'Bấm đúp một thư mục trên Desktop hay trong File Explorer: mở bằng SavvyFolder?'
Ask 'Mặc định' 'Win E mở SavvyFolder? (Sandbox phải ở toàn màn hình mới nhận phím này)'

# 5. Uninstall while still default: must restore File Explorer
Wait-User 'GỠ: để app đang mở, rồi vào Cài đặt Windows > Ứng dụng, gỡ SavvyFolder. Trình gỡ phải nhắc đóng app; đóng app, bấm Thử lại, gỡ tới hết.'
# Pressing Enter before uninstalling causes all checks below to falsely report "Failed".
while (-not $Dry -and (Test-Path $exe)) {
    if ((Read-Host "`nSAVVYFOLDER VẪN CÒN TRÊN MÁY. Gỡ xong rồi bấm Enter; gỡ không được thì gõ k") -eq 'k') { break }
}
Ask 'Gỡ' 'Trình gỡ có nhắc đóng app?'
Test-Row 'Gỡ' 'Thư mục cài đã sạch' { -not (Test-Path $dir) }
Test-Row 'Gỡ' 'Hết lối tắt và mục gỡ' { -not (Test-Path $link) -and -not (Test-Path $uninstall) }
Test-Row 'Gỡ' 'Đã trả thư mục, ổ đĩa và Win E cho File Explorer' {
    $left = 'Directory', 'Drive' | Where-Object { (Test-Path "$classes\$_\shell\sfe") -or (Get-Default "$classes\$_\shell") -eq 'sfe' }
    -not $left -and -not (Test-Path -LiteralPath "$winE\command")
}
# %APPDATA%\SavvyFolder only exists after changing settings; this folder exists from first launch.
Test-Row 'Gỡ' 'Giữ thiết lập của người dùng' { Test-Path (Join-Path $env:LOCALAPPDATA 'app.savvyfolder\EBWebView') }
Test-Row 'Gỡ' 'Không để lại đăng nhập Google Drive và OneDrive' { -not (Test-Path (Join-Path $env:LOCALAPPDATA 'app.savvyfolder\web')) }
Ask 'Gỡ' 'Bấm đúp một thư mục: mở lại bằng File Explorer, không báo lỗi?'

# 6. Any crashes during testing
$crashes = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002; StartTime = $started } -ErrorAction SilentlyContinue |
    Where-Object { $_.Message -match 'savvyfolder|sfe-shell-host|sfe\.exe' })
Add-Row 'Ổn định' 'Không có lần sập hay treo nào trong nhật ký Windows' $(if ($crashes) { 'Hỏng' } else { 'Đạt' }) $(if ($crashes) { ($crashes[0].Message -split '\r?\n')[0] })

$bad = @($rows | Where-Object result -eq 'Hỏng').Count
Write-Host "`nXong: $bad chỗ hỏng. Báo cáo đã nằm trên máy thật, trong target\sandbox\out. Đóng Sandbox là xóa hết." -ForegroundColor Cyan
