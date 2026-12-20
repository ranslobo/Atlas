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
!define MUI_WELCOMEPAGE_TEXT "Install Atlas, Atlas Tools, Filee, Cleanly, Argus and CodeGraph for your Windows account.$\r$\n$\r$\nAtlas will appear in the Start menu. Win+E is optional. File associations will stay as they are.$\r$\n$\r$\nFinish conversions and close Atlas, Atlas Tools, DirectLook and Argus before updating. Setup will ask Filee to exit."
!insertmacro MUI_PAGE_WELCOME
Page custom McpPage McpLeave
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Atlas.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!include "atlas-mcp.nsh"

!macro CheckWritable rel
  ${If} ${FileExists} "$INSTDIR\${rel}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${rel}" a
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Cannot update ${rel}. Close the app using it and click Retry. No files have been replaced." /SD IDCANCEL IDRETRY preflight
      Abort
    ${EndIf}
    FileClose $0
  ${EndIf}
!macroend

!macro StopShortcut
  ${If} $INSTDIR == "${APPDIR}"
  ${AndIf} ${FileExists} "$INSTDIR\atlas-shortcut.exe"
    nsExec::Exec /TIMEOUT=5000 '"$INSTDIR\atlas-shortcut.exe" --stop'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_ICONSTOP "Could not stop the Atlas shortcut helper." /SD IDOK
      Abort
    ${EndIf}
    Sleep 150
  ${EndIf}
!macroend

Section "Atlas"
  preflight:
  !insertmacro CheckWritable "Tools\AtlasTools.exe"
  !insertmacro CheckWritable "Atlas.exe"
  !insertmacro CheckWritable "directlook.exe"
  !insertmacro CheckWritable "atlas-agent.exe"
  !insertmacro CheckWritable "Cleanly\Cleanly.exe"
  !insertmacro CheckWritable "Argus\Argus.exe"
  !insertmacro CheckWritable "codegraph\node.exe"
  ; Only ask a running bundled Filee to quit. Never force-stop a conversion.
  ${If} ${FileExists} "$INSTDIR\Filee\Filee.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\Filee\Filee.exe" a
    ${If} ${Errors}
      DetailPrint "Waiting for Filee to exit..."
      nsExec::Exec /TIMEOUT=30000 '"$INSTDIR\Filee\Filee.exe" --quit'
      Pop $0
    ${Else}
      FileClose $0
    ${EndIf}
  ${EndIf}
  !insertmacro CheckWritable "Filee\Filee.exe"
  !insertmacro CheckWritable "Filee\Filee.dll"
  !insertmacro StopShortcut
  !insertmacro CheckWritable "atlas-shortcut.exe"
  SetOutPath "$INSTDIR"
  File "..\target\release\Atlas.exe"
  File "..\target\release\directlook.exe"
  File "..\target\release\atlas-shortcut.exe"
  File "..\target\release\atlas-agent.exe"
  File "..\LICENSE" "..\README.md" "..\README.upstream.md"
  SetOutPath "$INSTDIR\Filee"
  File /r /x data "..\target\release\Filee\*"
  SetOutPath "$INSTDIR\Filee\data"
  SetOverwrite off
  File /oname=settings.json "filee-settings.json"
  SetOverwrite on
  SetOutPath "$INSTDIR\Tools"
  File /r "..\target\release\Tools\*"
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
  ${If} $UseWinE == 1
    WriteRegStr HKCU "${RUNKEY}" "AtlasWinE" '"$INSTDIR\atlas-shortcut.exe" --run'
    Exec '"$INSTDIR\atlas-shortcut.exe" --run'
  ${Else}
    DeleteRegValue HKCU "${RUNKEY}" "AtlasWinE"
  ${EndIf}
  CreateShortcut "$SMPROGRAMS\Atlas Tools.lnk" "$INSTDIR\Tools\AtlasTools.exe"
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
  !insertmacro StopShortcut
  ClearErrors
  Delete "$INSTDIR\Atlas.exe"
  IfErrors 0 +3
  MessageBox MB_OK "Close Atlas before uninstalling." /SD IDOK
  Abort
  Delete "$INSTDIR\atlas-shortcut.exe"
  Delete "$INSTDIR\directlook.exe"
  Delete "$INSTDIR\atlas-agent.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README.upstream.md"
  Delete "$INSTDIR\LICENSE"
  !include "..\target\atlas-uninstall.nsh"
  StrCmp "$INSTDIR" "${APPDIR}" 0 done
  DeleteRegValue HKCU "${RUNKEY}" "AtlasWinE"
  Delete "$SMPROGRAMS\Atlas Tools.lnk"
  Delete "$SMPROGRAMS\Atlas.lnk"
  DeleteRegKey HKCU "${REGKEY}"
  done:
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
