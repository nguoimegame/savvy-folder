; Trình cài và gỡ SavvyFolder cho người dùng hiện tại, không cần quyền quản trị.
; Biên dịch bằng scripts/setup.ps1, nơi đặt VERSION, PAYLOAD, ICON, SIDE, OUT, SIZE_KB.
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
RequestExecutionLevel user
SetCompressor /SOLID lzma

; Đổi APP và CLASSES khi thử, để bản thử không đụng lối tắt, mục gỡ và lựa chọn mặc định của bản đang cài.
!ifndef APP
  !define APP "SavvyFolder"
!endif
!define EXE "savvyfolder.exe"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!ifndef CLASSES
  !define CLASSES "Software\Classes"
!endif
!define WIN_E "${CLASSES}\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh

Name "${APP}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${APP}"
BrandingText "${APP} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${APP}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey FileDescription "${APP} Setup"
VIAddVersionKey LegalCopyright "Copyright (C) 2026 nguoimegame, GPL-3.0-only"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; NSIS chọn theo ngôn ngữ Windows; không có thì dùng ngôn ngữ đầu tiên. Các câu riêng chỉ có tiếng Việt và tiếng Anh.
!macro Language name
  !insertmacro MUI_LANGUAGE "${name}"
  LangString Running ${LANG_${name}} "${APP} is running. Close it, then click Retry."
  LangString Old ${LANG_${name}} "${APP} requires Windows 11."
  LangString NoWebView ${LANG_${name}} "${APP} needs Microsoft Edge WebView2, which was not found on this PC. Without it, ${APP} cannot open.$\n$\nDownload it from Microsoft now?"
  LangString GetWebView ${LANG_${name}} "Your browser is downloading WebView2 from Microsoft. Open the downloaded file to install it, then click OK here."
!macroend
!insertmacro Language "English"
!insertmacro Language "Afrikaans"
!insertmacro Language "Albanian"
!insertmacro Language "Arabic"
!insertmacro Language "Armenian"
!insertmacro Language "Basque"
!insertmacro Language "Belarusian"
!insertmacro Language "Bosnian"
!insertmacro Language "Bulgarian"
!insertmacro Language "Catalan"
!insertmacro Language "Croatian"
!insertmacro Language "Czech"
!insertmacro Language "Danish"
!insertmacro Language "Dutch"
!insertmacro Language "Estonian"
!insertmacro Language "Farsi"
!insertmacro Language "Finnish"
!insertmacro Language "French"
!insertmacro Language "Galician"
!insertmacro Language "Georgian"
!insertmacro Language "German"
!insertmacro Language "Greek"
!insertmacro Language "Hebrew"
!insertmacro Language "Hindi"
!insertmacro Language "Hungarian"
!insertmacro Language "Icelandic"
!insertmacro Language "Indonesian"
!insertmacro Language "Irish"
!insertmacro Language "Italian"
!insertmacro Language "Japanese"
!insertmacro Language "Korean"
!insertmacro Language "Latvian"
!insertmacro Language "Lithuanian"
!insertmacro Language "Luxembourgish"
!insertmacro Language "Macedonian"
!insertmacro Language "Malay"
!insertmacro Language "Norwegian"
!insertmacro Language "NorwegianNynorsk"
!insertmacro Language "Polish"
!insertmacro Language "Portuguese"
!insertmacro Language "PortugueseBR"
!insertmacro Language "Romanian"
!insertmacro Language "Russian"
!insertmacro Language "ScotsGaelic"
!insertmacro Language "Serbian"
!insertmacro Language "SerbianLatin"
!insertmacro Language "SimpChinese"
!insertmacro Language "Slovak"
!insertmacro Language "Slovenian"
!insertmacro Language "Spanish"
!insertmacro Language "SpanishInternational"
!insertmacro Language "Swedish"
!insertmacro Language "Tatar"
!insertmacro Language "Thai"
!insertmacro Language "TradChinese"
!insertmacro Language "Turkish"
!insertmacro Language "Ukrainian"
!insertmacro Language "Uzbek"
!insertmacro Language "Welsh"
!insertmacro MUI_LANGUAGE "Vietnamese"
LangString Running ${LANG_VIETNAMESE} "${APP} đang chạy. Hãy đóng app rồi bấm Thử lại."
LangString Old ${LANG_VIETNAMESE} "${APP} cần Windows 11."
LangString NoWebView ${LANG_VIETNAMESE} "${APP} cần Microsoft Edge WebView2, nhưng máy này chưa có. Thiếu nó thì ${APP} không mở được.$\n$\nTải từ Microsoft ngay bây giờ?"
LangString GetWebView ${LANG_VIETNAMESE} "Trình duyệt đang tải WebView2 từ Microsoft. Hãy mở file vừa tải để cài, rồi bấm OK ở đây."

; File .exe đang chạy thì không mở để ghi được. Hỏi trước khi chép, để không cài dở dang.
!macro WaitClosed name
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${name}"
      ${ExitDo}
    ${EndIf}
    ; Đọc cờ lỗi là xóa cờ, nên chỉ hỏi một lần.
    ClearErrors
    FileOpen $0 "$INSTDIR\${name}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    ${If} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Running)" /SD IDCANCEL IDCANCEL`
      SetErrorLevel 2
      Quit
    ${EndIf}
  ${Loop}
!macroend
!macro WaitAllClosed
  !insertmacro WaitClosed "${EXE}"
  !insertmacro WaitClosed "sfe-shell-host.exe"
  !insertmacro WaitClosed "sfe.exe"
!macroend

; Đọc đúng giá trị mà WebView2 dùng để tìm bản đã cài, và phải có file thật: registry có thể còn ghi bản đã mất.
!define WEBVIEW "Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!macro FindWebView root key
  ReadRegStr $1 ${root} "${key}" "EBWebView"
  ${If} $1 != ""
  ${AndIf} ${FileExists} "$1\msedgewebview2.exe"
    StrCpy $0 1
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP "$(Old)" /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
FunctionEnd

Section
  SetRegView 64
  !insertmacro WaitAllClosed
  ; Bản mới có thể bỏ bớt file, nên thay cả thư mục trình xem. Chỉ xóa ở nơi đúng là đã cài app.
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    RMDir /r "$INSTDIR\extensions"
  ${EndIf}
  ; Hai script của bản cài bằng zip.
  Delete "$INSTDIR\install.ps1"
  Delete "$INSTDIR\uninstall.ps1"
  SetOutPath "$INSTDIR"
  File /r /x install.ps1 /x uninstall.ps1 "${PAYLOAD}\*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortCut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "nguoimegame"
  WriteRegStr HKCU "${UNINSTALL}" "URLInfoAbout" "https://github.com/nguoimegame/savvy-folder"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" ${SIZE_KB}
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1

  ; Chỉ hỏi, không chặn: kiểm nhầm thì người dùng vẫn cài được. Cài im lặng (/S) thì không hỏi.
  StrCpy $0 0
  !insertmacro FindWebView HKLM "SOFTWARE\WOW6432Node\${WEBVIEW}"
  !insertmacro FindWebView HKCU "Software\${WEBVIEW}"
  ${If} $0 == 0
  ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONEXCLAMATION "$(NoWebView)" /SD IDNO IDYES`
    ExecShell "open" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
    MessageBox MB_OK|MB_ICONINFORMATION "$(GetWebView)"
  ${EndIf}
SectionEnd

; Trả lại File Explorer, chỉ khi khóa đang trỏ vào đúng bản này. Khớp `write_default` trong src-tauri/src/system.rs.
!macro ReleaseShell kind
  ReadRegStr $0 HKCU "${CLASSES}\${kind}\shell\sfe\command" ""
  ${If} $0 == '"$INSTDIR\${EXE}" --open "%1"'
    DeleteRegKey HKCU "${CLASSES}\${kind}\shell\sfe"
    ReadRegStr $0 HKCU "${CLASSES}\${kind}\shell" ""
    ${If} $0 == "sfe"
      DeleteRegValue HKCU "${CLASSES}\${kind}\shell" ""
    ${EndIf}
  ${EndIf}
!macroend

Section Uninstall
  SetRegView 64
  !insertmacro WaitAllClosed
  !insertmacro ReleaseShell Directory
  !insertmacro ReleaseShell Drive
  ReadRegStr $0 HKCU "${WIN_E}\command" ""
  ${If} $0 == '"$INSTDIR\${EXE}"'
    DeleteRegKey HKCU "${WIN_E}"
  ${EndIf}
  Delete "$SMPROGRAMS\${APP}.lnk"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\sfe-shell-host.exe"
  Delete "$INSTDIR\sfe.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  RMDir /r "$INSTDIR\extensions"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
