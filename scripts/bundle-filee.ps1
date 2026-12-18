# The app and CLI share Filee's self-contained runtime, not a system installation.
param([string]$Destination = "$PSScriptRoot\..\target\debug", [switch]$TestWheel)
$ErrorActionPreference = 'Stop'
$cache = "$PSScriptRoot\..\target\plus-cache"
$version = '2.6.0'
$name = "Filee-$version-win-Portable.zip"
$archive = Join-Path $cache $name
$dir = Join-Path $Destination 'Filee'
if (!(Test-Path "$dir\Filee.exe")) {
    New-Item -ItemType Directory -Force -Path $cache,$dir | Out-Null
    if (!(Test-Path $archive)) {
        Invoke-WebRequest -UseBasicParsing "https://github.com/KnifeLemon/Filee/releases/download/v$version/$name" -OutFile "$archive.part"
        Move-Item -LiteralPath "$archive.part" -Destination $archive
    }
    # Pinned official release asset digest.
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne '2ef292df94144f5951c81c5f8c1f8bb801a23f6b1ca04d5ec5c74f82c11d6d5f') {
        throw 'Filee release integrity check failed'
    }
    tar.exe -xf $archive -C $dir
    if ($LASTEXITCODE) { throw 'Filee extraction failed' }
}
# Filee's first --convert request may arrive before any mouse event. Build the
# patched UI from the exact portable release; retain its CLI, engines and runtime.
$revision = 'c85d7a8846fbca556c258a0f047dd044bc5fd525'
$source = Join-Path $cache "Filee-src-$version"
$publish = Join-Path $cache "Filee-$version-atlas"
if (!(Test-Path "$source\.git")) {
    git clone --quiet --depth 1 --branch "v$version" https://github.com/KnifeLemon/Filee.git $source
    if ($LASTEXITCODE) { throw 'Could not fetch Filee source' }
}
if ((git -C $source rev-parse HEAD) -ne $revision) { throw 'Unexpected Filee source revision' }
foreach ($name in 'filee-cursor.patch','filee-selection.patch') {
    $patch = Join-Path $PSScriptRoot $name
    git -C $source apply --reverse --check --quiet $patch 2>$null
    if ($LASTEXITCODE) {
        git -C $source apply $patch
        if ($LASTEXITCODE) { throw "Could not apply $name" }
    }
}
$localSdk = Join-Path $cache 'dotnet10\dotnet.exe'
$dotnet = if (Test-Path $localSdk) { $localSdk } else { 'dotnet' }
Push-Location $source
try {
    & ./build/fetch-fonts.ps1
    if ($TestWheel) {
        Copy-Item "$PSScriptRoot\AtlasWheelTests.cs" tests/Filee.App.Tests/AtlasWheelTests.cs -Force
        & $dotnet test tests/Filee.App.Tests/Filee.App.Tests.csproj --filter FullyQualifiedName~AtlasWheelTests
        if ($LASTEXITCODE) { throw 'Filee wheel selection test failed' }
    }
    & $dotnet publish src/Filee.App/Filee.App.csproj -c Release -r win-x64 --self-contained -p:PublishReadyToRun=true -p:FileeRelease=true -o $publish
    if ($LASTEXITCODE) { throw 'Building the Filee UI requires the .NET 10 SDK' }
} finally { Pop-Location }
foreach ($ui in 'Filee.dll','Filee.pdb') {
    Copy-Item -LiteralPath "$publish\$ui" -Destination "$dir\$ui" -Force
}
foreach ($file in 'LICENSE','THIRD-PARTY-NOTICES.md') {
    if (!(Test-Path "$dir\$file")) {
        Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/KnifeLemon/Filee/c85d7a8846fbca556c258a0f047dd044bc5fd525/$file" -OutFile "$dir\$file"
    }
}
if (!(Test-Path "$dir\filee.portable") -or !(Test-Path "$dir\filee-cli.exe")) { throw 'Incomplete portable Filee' }
New-Item -ItemType Directory -Force -Path "$dir\data" | Out-Null
if (!(Test-Path "$dir\data\settings.json")) {
    Copy-Item -LiteralPath "$PSScriptRoot\filee-settings.json" -Destination "$dir\data\settings.json"
}
$actual = & "$dir\filee-cli.exe" version
if ($LASTEXITCODE -or "$actual" -notmatch '(^|\s)2\.6\.0(\s|$)') { throw "Expected Filee $version; got $actual" }
