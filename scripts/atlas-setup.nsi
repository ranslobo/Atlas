Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!define APPDIR "$LOCALAPPDATA\Programs\Atlas"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Atlas"
Name "Atlas"
OutFile "..\target\Atlas-Setup-x64.exe"
InstallDir "${APPDIR}"
SetCompressor /SOLID zlib
!define MUI_ICON "..\crates\rf-app\assets\atlas.ico"
!define MUI_UNICON "..\crates\rf-app\assets\atlas.ico"
!define MUI_WELCOMEPAGE_TEXT "Install Atlas, Filee, Cleanly, Argus and CodeGraph for your Windows account.$\r$\n$\r$\nAtlas will appear in the Start menu. Windows shortcuts and file associations will stay as they are.$\r$\n$\r$\nClose Atlas and Argus and quit Filee from the tray before updating."
!insertmacro MUI_PAGE_WELCOME
Page custom McpPage McpLeave
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Atlas.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!include "atlas-mcp.nsh"

Section "Atlas"
  SetOutPath "$INSTDIR"
  File "..\target\release\Atlas.exe"
  File "..\target\release\atlas-agent.exe"
  File "..\LICENSE" "..\README.md" "..\README.upstream.md"
  SetOutPath "$INSTDIR\Filee"
  File /r /x data "..\target\release\Filee\*"
  SetOutPath "$INSTDIR\Filee\data"
  SetOverwrite off
  File /oname=settings.json "filee-settings.json"
  SetOverwrite on
  SetOutPath "$INSTDIR\Cleanly"
  File /r "..\target\release\Cleanly\*"
  SetOutPath "$INSTDIR\Argus"
  File /r "..\target\release\Argus\*"
  SetOutPath "$INSTDIR\codegraph"
  File /r "..\target\release\codegraph\*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  !insertmacro ConnectClient $UseCodex codex "Codex"
  !insertmacro ConnectClient $UseClaude claude "Claude Code"
  ; An explicit /D override is a portable staging install, without user registration.
  StrCmp "$INSTDIR" "${APPDIR}" 0 done
  CreateShortcut "$SMPROGRAMS\Atlas.lnk" "$INSTDIR\Atlas.exe"
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "Atlas"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\Atlas.exe"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
  done:
SectionEnd

Section "Uninstall"
  IfFileExists "$INSTDIR\Atlas.exe" +2
  Abort
  ClearErrors
  Delete "$INSTDIR\Atlas.exe"
  IfErrors 0 +3
  MessageBox MB_OK "Close Atlas before uninstalling." /SD IDOK
  Abort
  Delete "$INSTDIR\atlas-agent.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README.upstream.md"
  Delete "$INSTDIR\LICENSE"
  !include "..\target\atlas-uninstall.nsh"
  StrCmp "$INSTDIR" "${APPDIR}" 0 done
  Delete "$SMPROGRAMS\Atlas.lnk"
  DeleteRegKey HKCU "${REGKEY}"
  done:
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
