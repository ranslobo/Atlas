param([Parameter(Mandatory)][string]$Bin)
$ErrorActionPreference = 'Stop'
foreach ($name in 'Atlas.exe','directlook.exe','atlas-shortcut.exe','atlas-agent.exe','Cleanly\Cleanly.exe','Cleanly\resources\app\dist\index.html','Cleanly\resources\app\dist-electron\main.js','Cleanly\resources\app\dist-electron\preload.cjs') {
    if (!(Test-Path -LiteralPath "$bin\$name")) { throw "Missing Atlas binary: $name" }
}
if (!(Test-Path "$bin\codegraph\node.exe")) { & "$PSScriptRoot\bundle-codegraph.ps1" -Destination $bin }
if (!(Test-Path "$bin\Argus\Argus.exe")) { & "$PSScriptRoot\bundle-argus.ps1" -Destination $bin }
$dotnet = "$PSScriptRoot\..\target\plus-cache\dotnet10\dotnet.exe"
if (!(Test-Path $dotnet)) { $dotnet = 'dotnet' }
& $dotnet publish "$PSScriptRoot\Tools\AtlasTools.csproj" -c Release -r win-x64 --self-contained -o "$bin\Tools"
if ($LASTEXITCODE) { throw "Atlas Tools publish failed" }
& "$PSScriptRoot\bundle-filee.ps1" -Destination $bin
foreach ($name in 'Argus\LICENSE','Argus\THIRD-PARTY-NOTICES.txt','Argus\Argus-source.zip','codegraph\LICENSE-CodeGraph.txt','codegraph\LICENSE-Node.txt') {
    if (!(Test-Path -LiteralPath "$bin\$name")) { throw "Missing bundled file: $name" }
}
$pkg = Get-Content "$bin\codegraph\package.json" -Raw | ConvertFrom-Json
if ($pkg.version -ne '1.6.2' -or $pkg.name -ne '@colbymchenry/codegraph-win32-x64') { throw 'Unexpected CodeGraph bundle' }
