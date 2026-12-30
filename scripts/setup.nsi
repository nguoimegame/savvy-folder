; Per-user SavvyFolder installer and uninstaller, no administrator privileges required.
; Compiled by scripts/setup.ps1, which defines VERSION, PAYLOAD, ICON, SIDE, OUT, and SIZE_KB.
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
RequestExecutionLevel user
SetCompressor /SOLID lzma

; Override APP and CLASSES when testing so test builds do not collide with the installed build's
; shortcuts, uninstall entry, or default-explorer setting.
!ifndef APP
  !define APP "SavvyFolder"
!endif
!define EXE "savvyfolder.exe"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!ifndef CLASSES
  !define CLASSES "Software\Classes"
!endif
; Folder in %LOCALAPPDATA% named after `identifier` in tauri.conf.json.
!ifndef PROFILE
  !define PROFILE "app.savvyfolder"
!endif
!define WIN_E "${CLASSES}\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow"

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include FileFunc.nsh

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
; `/UPDATE`: started by the app itself, which is closing. Shows only the progress page, then opens
; the app again.
Var Updating
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfUpdating
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfUpdating
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; NSIS picks based on Windows language, falling back to the first language. Custom strings are
; only in Vietnamese and English.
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

; A running .exe cannot be opened for writing. Prompt before copying to avoid a partial install.
; When updating, the app is still closing: give it 15 seconds first.
Var Patience
!macro WaitClosed name
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${name}"
      ${ExitDo}
    ${EndIf}
    ; Reading the error flag clears it, so check it only once.
    ClearErrors
    FileOpen $0 "$INSTDIR\${name}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    ${If} $Patience > 0
      IntOp $Patience $Patience - 1
      Sleep 250
      ${Continue}
    ${EndIf}
    ${If} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Running)" /SD IDCANCEL IDCANCEL`
      ; The app closed itself for this update: give it back.
      ${If} $Updating == 1
        Exec '"$INSTDIR\${EXE}"'
      ${EndIf}
      SetErrorLevel 2
      Quit
    ${EndIf}
  ${Loop}
!macroend
!macro WaitAllClosed
  !insertmacro WaitClosed "${EXE}"
  !insertmacro WaitClosed "sfe-shell-host.exe"
  ; An AI app may keep sfe.exe running in the background. Windows allows renaming a running .exe, so
  ; an update moves it aside; that AI app uses the new one next time it starts it.
  ${If} $Updating == 1
    Delete "$INSTDIR\sfe.old.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\sfe.exe" a
    ${If} ${Errors}
      Rename "$INSTDIR\sfe.exe" "$INSTDIR\sfe.old.exe"
    ${Else}
      FileClose $0
    ${EndIf}
  ${EndIf}
  !insertmacro WaitClosed "sfe.exe"
!macroend

; Read the exact value WebView2 uses to locate an install, and verify the file exists: the
; registry may still point to a deleted build.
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
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Updating 1
    StrCpy $Patience 60
  ${EndIf}
FunctionEnd

Function SkipIfUpdating
  ${If} $Updating == 1
    Abort
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ${If} $Updating == 1
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
FunctionEnd

Section
  SetRegView 64
  !insertmacro WaitAllClosed
  ; Newer releases may drop files, so replace the whole viewers folder. Only delete inside a
  ; verified app install directory.
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    RMDir /r "$INSTDIR\extensions"
  ${EndIf}
  ; The two scripts from the zip distribution.
  Delete "$INSTDIR\install.ps1"
  Delete "$INSTDIR\sfe.old.exe"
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

  ; Prompt only, do not block: if the check misfires, the user can still install. Silent install
  ; (/S) skips the prompt.
  StrCpy $0 0
  !insertmacro FindWebView HKLM "SOFTWARE\WOW6432Node\${WEBVIEW}"
  !insertmacro FindWebView HKCU "Software\${WEBVIEW}"
  ${If} $0 == 0
  ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONEXCLAMATION "$(NoWebView)" /SD IDNO IDYES`
    ExecShell "open" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
    MessageBox MB_OK|MB_ICONINFORMATION "$(GetWebView)"
  ${EndIf}
SectionEnd

; Restore File Explorer only if the key points to this build. Matches `write_default` in
; src-tauri/src/system.rs.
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
  Delete "$INSTDIR\sfe.old.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  RMDir /r "$INSTDIR\extensions"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
  ; Google and Microsoft sign-ins must not outlive the app; its other data stays. The browser
  ; process may hold files for a moment after the app closes.
  StrCpy $1 20
  ${DoWhile} ${FileExists} "$LOCALAPPDATA\${PROFILE}\web\*.*"
    RMDir /r "$LOCALAPPDATA\${PROFILE}\web"
    IntOp $1 $1 - 1
    ${If} $1 == 0
      ${ExitDo}
    ${EndIf}
    ${If} ${FileExists} "$LOCALAPPDATA\${PROFILE}\web\*.*"
      Sleep 250
    ${EndIf}
  ${Loop}
SectionEnd
