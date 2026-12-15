param([string]$Destination = "$PSScriptRoot\..\target\debug")
$ErrorActionPreference = 'Stop'
$version = '1.6.2'
$dir = Join-Path $Destination 'codegraph'
$cache = Join-Path $PSScriptRoot '..\target\plus-cache'
New-Item -ItemType Directory -Force -Path $cache,$Destination | Out-Null
$archive = Join-Path $cache "codegraph-win32-x64-$version.tgz"
if (!(Test-Path -LiteralPath $archive)) {
    Invoke-WebRequest -UseBasicParsing "https://registry.npmjs.org/@colbymchenry/codegraph-win32-x64/-/codegraph-win32-x64-$version.tgz" -OutFile "$archive.part"
    Move-Item -LiteralPath "$archive.part" -Destination $archive
}
# Verify the pinned npm distribution integrity before unpacking executable code.
$hash = [Security.Cryptography.SHA512]::Create()
$stream = [IO.File]::OpenRead($archive)
try { $sri = [Convert]::ToBase64String($hash.ComputeHash($stream)) } finally { $stream.Dispose(); $hash.Dispose() }
if ($sri -cne '3psrtVSdZIoqHLmdeL1b9OCPeKtuPKmVjg2/3XcOLaBwu0osMRwYFHG6uN1iSKQOKfre8jL+t2KXV8fYl1VxAQ==') { throw 'CodeGraph package integrity mismatch' }
$stage = Join-Path $cache ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $stage | Out-Null
tar.exe -xzf $archive -C $stage --strip-components 1
if ($LASTEXITCODE) { throw 'CodeGraph extraction failed' }
Invoke-WebRequest -UseBasicParsing 'https://raw.githubusercontent.com/colbymchenry/codegraph/6560052a6f856855d3f71eee838fd66ccfa4285d/LICENSE' -OutFile "$stage\LICENSE-CodeGraph.txt"
Invoke-WebRequest -UseBasicParsing 'https://raw.githubusercontent.com/nodejs/node/v24.16.0/LICENSE' -OutFile "$stage\LICENSE-Node.txt"
if (Test-Path -LiteralPath $dir) { throw "Already present: $dir" }
Move-Item -LiteralPath $stage -Destination $dir
& "$dir\node.exe" --liftoff-only --disable-warning=ExperimentalWarning "$dir\lib\dist\bin\codegraph.js" --version
if ($LASTEXITCODE) { throw 'Bundled runtime failed' }
