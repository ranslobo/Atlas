param([string]$Destination = "$PSScriptRoot\..\target\debug")
$ErrorActionPreference = 'Stop'
$tag = 'v0.8.0'
$commit = 'ce337336127e43fd410759c22668ac285636fa7d'
$dir = Join-Path $Destination 'Argus'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$exe = Join-Path $dir 'Argus.exe'
if (!(Test-Path -LiteralPath $exe)) {
    Invoke-WebRequest -UseBasicParsing "https://github.com/Ray-lea/Argus/releases/download/$tag/Argus_0.8.0_x64.exe" -OutFile "$exe.part"
    # Release integrity: GitHub's published digest for the unmodified x64 portable executable.
    if ((Get-FileHash -LiteralPath "$exe.part" -Algorithm SHA256).Hash -ne 'cb58ed8061b9457cd30c8088fac00eba2efef4f2d23942c8344169c26aae993b') { throw 'Argus integrity mismatch' }
    Move-Item -LiteralPath "$exe.part" -Destination $exe
}
foreach ($file in 'LICENSE','THIRD-PARTY-NOTICES.txt') {
    Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/Ray-lea/Argus/$commit/$file" -OutFile "$dir\$file"
}
Invoke-WebRequest -UseBasicParsing "https://codeload.github.com/Ray-lea/Argus/zip/$commit" -OutFile "$dir\Argus-source.zip"
"Argus $tag | https://github.com/Ray-lea/Argus/releases/tag/$tag | $commit | Unmodified portable build. Source and build instructions in Argus-source.zip." | Set-Content "$dir\README.txt"
Get-Item $exe | Select-Object FullName,Length
