# After cargo build --release --locked -p rf-app --bin Atlas --bin atlas-agent
param([string]$MakeNSIS = 'makensis.exe')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$bin = Join-Path $root 'target\release'
foreach ($name in 'Atlas.exe','atlas-agent.exe','Cleanly\Cleanly.exe','Cleanly\resources\app\dist\index.html','Cleanly\resources\app\dist-electron\main.js') {
    if (!(Test-Path -LiteralPath "$bin\$name")) { throw "Missing release binary: $name" }
}
if (!(Test-Path "$bin\codegraph\node.exe")) { & "$PSScriptRoot\bundle-codegraph.ps1" -Destination $bin }
if (!(Test-Path "$bin\Argus\Argus.exe")) { & "$PSScriptRoot\bundle-argus.ps1" -Destination $bin }
& "$PSScriptRoot\bundle-filee.ps1" -Destination $bin
foreach ($name in 'Argus\LICENSE','Argus\THIRD-PARTY-NOTICES.txt','Argus\Argus-source.zip','codegraph\LICENSE-CodeGraph.txt','codegraph\LICENSE-Node.txt') {
    if (!(Test-Path -LiteralPath "$bin\$name")) { throw "Missing bundled file: $name" }
}
$pkg = Get-Content "$bin\codegraph\package.json" -Raw | ConvertFrom-Json
if ($pkg.version -ne '1.6.2' -or $pkg.name -ne '@colbymchenry/codegraph-win32-x64') { throw 'Unexpected CodeGraph bundle' }
# Remove only packaged files. Leave profiles and any user-created files untouched.
$commands = foreach ($name in 'Argus','codegraph','Cleanly','Filee') {
    $items = Get-ChildItem -LiteralPath "$bin\$name" -Force -Recurse | Sort-Object FullName -Descending
    foreach ($item in $items) {
        $path = $item.FullName.Substring($bin.Length + 1).Replace('$','$$')
        if ($path -eq 'Filee\data' -or $path -like 'Filee\data\*') { continue }
        if ($item.PSIsContainer) { 'RMDir "$INSTDIR\' + $path + '"' }
        else { 'Delete "$INSTDIR\' + $path + '"' }
    }
    'RMDir "$INSTDIR\' + $name + '"'
}
$commands | Set-Content -Encoding UTF8 "$root\target\atlas-uninstall.nsh"
$version = (Get-Item "$bin\Atlas.exe").VersionInfo.ProductVersion
& $MakeNSIS /V2 "/DVERSION=$version" "$PSScriptRoot\atlas-setup.nsi"
if ($LASTEXITCODE) { throw "NSIS exited with code $LASTEXITCODE" }
Get-Item "$root\target\Atlas-Setup-x64.exe" | Select-Object FullName,Length
