; LocalLLM Studio v4.8.0 - Windows installer (NSIS, per-user, no admin required)
; Build:  makensis -DUNPACKED=<staging dir> installer.nsi
; The staging dir must contain: LocalLLM-Studio.exe, WebView2Loader.dll,
; engines\llama\*, engines\sd\*, app.ico, README-START-HERE.txt, ...

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APPNAME "LocalLLM Studio"
!define APPVERSION "4.8.0"
!define COMPANY "LocalLLM"
!define APPEXE "LocalLLM-Studio.exe"
!define ESTSIZE 240000

Name "${APPNAME}"
OutFile "LocalLLM-Studio-Setup-${APPVERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\LocalLLM Studio"
InstallDirRegKey HKCU "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true

; ---- MUI setup ----
!define MUI_ICON "${UNPACKED}\app.ico"
!define MUI_UNICON "${UNPACKED}\app.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APPEXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APPNAME}"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_LINK "Everything runs locally - chat, vision and image generation on your own GPU"
!define MUI_FINISHPAGE_LINK_LOCATION "https://github.com/ggml-org/llama.cpp"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_DIRECTORYPAGE_TEXT_TOP "Install ${APPVERSION} (about 240 MB).$\r$\nYour models and chats in $APPDATA\LocalLLM Studio are never touched by setup or uninstall."
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ; kill running instances so files can be replaced
  ExecWait 'taskkill /IM "${APPEXE}" /F' $0

  ; WebView2 runtime check (preinstalled on Windows 10/11; warn if absent)
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${If} $0 == ""
      MessageBox MB_YESNO|MB_ICONQUESTION \
        "The Microsoft WebView2 runtime was not found on this PC.$\r$\n$\r$\n\
        ${APPNAME} needs it to draw its window (most Windows 10/11 PCs already have it installed).$\r$\n$\r$\n\
        Click YES to open the official Microsoft download page now, then run this installer again." \
        IDNO +2
        ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "Install" SecCore
  SetOutPath "$INSTDIR"
  File "${UNPACKED}\${APPEXE}"
  ; required at runtime - the exe will not start without it next to it
  File "${UNPACKED}\WebView2Loader.dll"
  File "${UNPACKED}\app.ico"
  File /oname=README-START-HERE.txt "${UNPACKED}\README-START-HERE.txt"
  File /oname=LICENSE "${UNPACKED}\LICENSE"
  File "${UNPACKED}\Run-Diagnostics.bat"
  File /r "${UNPACKED}\engines"

  ; uninstaller + registry
  WriteUninstaller "$INSTDIR\Uninstall ${APPNAME}.exe"
  WriteRegStr HKCU "Software\${APPNAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "DisplayVersion" "${APPVERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "Publisher" "${COMPANY}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "DisplayIcon" "$INSTDIR\app.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "UninstallString" '"$INSTDIR\Uninstall ${APPNAME}.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "EstimatedSize" ${ESTSIZE}
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "NoModify" 1
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}" "NoRepair" 1

  ; start menu
  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk" "$INSTDIR\${APPEXE}" "" "$INSTDIR\app.ico" 0
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Uninstall ${APPNAME}.lnk" "$INSTDIR\Uninstall ${APPNAME}.exe" "" "$INSTDIR\app.ico" 0
  ; desktop
  CreateShortCut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\${APPEXE}" "" "$INSTDIR\app.ico" 0
SectionEnd

Section "Uninstall"
  ExecWait 'taskkill /IM "${APPEXE}" /F' $0
  RMDir /REBOOTOK /r "$INSTDIR"
  RMDir /REBOOTOK /r "$SMPROGRAMS\${APPNAME}"
  Delete /REBOOTOK "$DESKTOP\${APPNAME}.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}"
  DeleteRegKey HKCU "Software\${APPNAME}"
  MessageBox MB_OK|MB_ICONINFORMATION \
    "${APPNAME} was removed.$\r$\n$\r$\n\
    Your models, chats and settings were kept in:$\r$\n\
    $APPDATA\LocalLLM Studio$\r$\n$\r$\n\
    Delete that folder manually if you want a fully clean disk."
SectionEnd
