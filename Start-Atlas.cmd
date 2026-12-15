@echo off
setlocal
set "RUSTYFILES_CONFIG_DIR=%LOCALAPPDATA%\Atlas"
set "RUSTYFILES_MULTI_INSTANCE=1"
set "RUSTYFILES_NO_DOCK=1"
if not exist "%RUSTYFILES_CONFIG_DIR%" mkdir "%RUSTYFILES_CONFIG_DIR%"
if not exist "%RUSTYFILES_CONFIG_DIR%\settings.toml" copy /y "%~dp0atlas-settings.toml" "%RUSTYFILES_CONFIG_DIR%\settings.toml" >nul
start "" "%~dp0target\debug\Atlas.exe" %*
