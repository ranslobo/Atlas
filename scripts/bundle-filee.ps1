# The app and CLI share Filee's self-contained runtime, not a system installation.
param([string]$Destination = "$PSScriptRoot\..\target\debug")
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
