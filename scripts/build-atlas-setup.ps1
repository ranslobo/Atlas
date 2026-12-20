# After cargo build --release --locked -p rf-app --bin Atlas --bin directlook --bin atlas-shortcut --bin atlas-agent
param([string]$MakeNSIS = 'makensis.exe')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$bin = Join-Path $root 'target\release'
& "$PSScriptRoot\prepare-atlas.ps1" -Bin $bin
# Remove only packaged files. Leave profiles and any user-created files untouched.
$commands = foreach ($name in 'Tools','Argus','codegraph','Cleanly','Filee') {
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
