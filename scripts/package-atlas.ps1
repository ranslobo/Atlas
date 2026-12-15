# Run from a Windows x64 checkout. The archive does not require npm, Node or CodeGraph on PATH.
param([ValidateSet('debug','release')][string]$Profile='debug')
$ErrorActionPreference='Stop'
$root = Split-Path $PSScriptRoot
$bin = Join-Path $root "target\$Profile"
if (!(Test-Path "$bin\codegraph\node.exe")) { & "$PSScriptRoot\bundle-codegraph.ps1" -Destination $bin }
if (!(Test-Path "$bin\Argus\Argus.exe")) { & "$PSScriptRoot\bundle-argus.ps1" -Destination $bin }
& "$PSScriptRoot\bundle-filee.ps1" -Destination $bin
foreach ($file in 'LICENSE','THIRD-PARTY-NOTICES.txt','Argus-source.zip') {
    if (!(Test-Path "$bin\Argus\$file")) { throw "Incomplete Argus bundle: $file" }
}
$pkg = Get-Content "$bin\codegraph\package.json" -Raw | ConvertFrom-Json
if ($pkg.version -ne '1.6.2' -or $pkg.name -ne '@colbymchenry/codegraph-win32-x64') { throw 'Wrong CodeGraph version or architecture' }
$stage = Join-Path $root "target\plus-cache\$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item -LiteralPath "$root\LICENSE","$root\atlas-settings.toml","$root\README.md","$root\README.upstream.md" -Destination $stage
(Get-Content -Raw "$root\Start-Atlas.cmd").Replace('target\debug\','') | Set-Content -Encoding ascii "$stage\Start-Atlas.cmd"
$archive = Join-Path $root "target\Atlas-win-x64-$Profile.zip"
New-Item -ItemType Directory "$stage\Filee\data" | Out-Null
Copy-Item -LiteralPath "$PSScriptRoot\filee-settings.json" -Destination "$stage\Filee\data\settings.json"
$fileeFiles = Get-ChildItem -LiteralPath "$bin\Filee" | Where-Object Name -ne 'data' | ForEach-Object { "Filee/$($_.Name)" }
tar.exe -a -cf $archive -C $bin Atlas.exe atlas-agent.exe codegraph Argus Cleanly @fileeFiles -C $stage Filee/data/settings.json Start-Atlas.cmd atlas-settings.toml LICENSE README.md README.upstream.md
if ($LASTEXITCODE) { throw 'Failed to package Atlas' }
Get-Item -LiteralPath $archive | Select-Object FullName,Length
