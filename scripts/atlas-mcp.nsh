!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
Var WinEBox
Var UseWinE

Function .onInit
  StrCpy $UseWinE 0
  ReadRegStr $0 HKCU "${RUNKEY}" "AtlasWinE"
  ${If} $0 == '"${APPDIR}\atlas-shortcut.exe" --run'
    StrCpy $UseWinE 1
  ${EndIf}
FunctionEnd

Var CodexBox
Var ClaudeBox
Var FolderBox
Var UseCodex
Var UseClaude
Var McpFolder
Var Available
!define MCP_HELPER '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NonInteractive -NoProfile -File "$PLUGINSDIR\atlas-mcp.ps1"'

Function McpPage
  !insertmacro MUI_HEADER_TEXT "Windows shortcut and AI assistants" "Optional integrations for this Windows account"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "atlas-mcp.ps1"
  nsExec::Exec /TIMEOUT=15000 '${MCP_HELPER} detect'
  Pop $Available
  nsDialogs::Create 1018
  Pop $0
  StrCmp $0 error 0 +2
  Abort
  ${NSD_CreateLabel} 0 0 100% 18u "Select clients to connect, or leave both unchecked to skip. Existing entries stay unchanged."
  Pop $0
  ${NSD_CreateCheckbox} 0 21u 100% 12u "Codex"
  Pop $CodexBox
  ${NSD_CreateCheckbox} 0 37u 100% 12u "Claude Code"
  Pop $ClaudeBox
  ${If} $Available != 11
  ${AndIf} $Available != 13
    EnableWindow $CodexBox 0
    ${NSD_SetText} $CodexBox "Codex (compatible CLI not detected)"
    StrCpy $UseCodex 0
  ${EndIf}
  ${If} $Available != 12
  ${AndIf} $Available != 13
    EnableWindow $ClaudeBox 0
    ${NSD_SetText} $ClaudeBox "Claude Code (compatible CLI not detected)"
    StrCpy $UseClaude 0
  ${EndIf}
  ${NSD_SetState} $CodexBox $UseCodex
  ${NSD_SetState} $ClaudeBox $UseClaude
  ${NSD_CreateLabel} 0 58u 100% 12u "Folder for file listing, conversion and CodeGraph"
  Pop $0
  StrCmp $McpFolder "" 0 +2
  StrCpy $McpFolder "$DOCUMENTS"
  ${NSD_CreateDirRequest} 0 72u 76% 14u "$McpFolder"
  Pop $FolderBox
  ${NSD_CreateBrowseButton} 78% 71u 22% 16u "Browse..."
  Pop $0
  ${NSD_OnClick} $0 ChooseRoot
  ${NSD_CreateLabel} 0 91u 100% 26u "Tools can inspect containers and processes outside this folder and permanently delete reviewed cleanup items. Keep approvals enabled."
  Pop $0
  ${NSD_CreateCheckbox} 0 116u 100% 12u "Open Atlas with Win+E (start shortcut helper at sign-in)"
  Pop $WinEBox
  ${NSD_SetState} $WinEBox $UseWinE
  nsDialogs::Show
FunctionEnd

Function ChooseRoot
  Pop $0
  ${NSD_GetText} $FolderBox $1
  nsDialogs::SelectFolderDialog "Choose Atlas folder" "$1"
  Pop $0
  StrCmp $0 error +2
  ${NSD_SetText} $FolderBox "$0"
FunctionEnd

Function McpLeave
  ${NSD_GetState} $WinEBox $UseWinE
  ${NSD_GetState} $CodexBox $UseCodex
  ${NSD_GetState} $ClaudeBox $UseClaude
  ${NSD_GetText} $FolderBox $McpFolder
  ${If} $UseCodex == 1
  ${OrIf} $UseClaude == 1
    StrCmp $McpFolder "" invalid
    GetFullPathName $0 "$McpFolder"
    IfFileExists "$0\*.*" valid invalid
    invalid:
    MessageBox MB_ICONEXCLAMATION "Choose an existing folder for Atlas."
    Abort
    valid:
    StrCpy $McpFolder "$0"
  ${EndIf}
FunctionEnd

!macro ConnectClient flag client label
  ${If} ${flag} == 1
    DetailPrint "Connecting ${label}..."
    nsExec::Exec /TIMEOUT=30000 '${MCP_HELPER} ${client} "$INSTDIR\atlas-agent.exe" "$McpFolder\."'
    Pop $0
    ${If} $0 == 0
      DetailPrint "Connected ${label}. Restart the client to load Atlas."
    ${Else}
      MessageBox MB_ICONINFORMATION "Atlas was installed, but no new entry was added to ${label}. Check for an existing 'atlas' server or configure it manually using README.md." /SD IDOK
    ${EndIf}
  ${EndIf}
!macroend
