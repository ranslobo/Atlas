# Called by setup in a private working directory. Never evaluate shell command strings.
param(
    [ValidateSet('detect','codex','claude')][string]$Action = 'detect',
    [string]$Agent, [string]$Folder
)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

function Find-Client($name) {
    # Prefer native CLIs. For npm shims invoke node directly (paths can contain cmd metacharacters).
    $native = Get-Command "$name.exe" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    $prefix = @()
    if ($native) { $exe = $native.Source }
    else {
        $shim = Get-Command "$name.cmd" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$shim) { return }
        $dir = Split-Path $shim.Source
        $module = if ($name -eq 'codex') { '@openai\codex\bin\codex.js' } else { '@anthropic-ai\claude-code\cli.js' }
        $entry = Join-Path $dir "node_modules\$module"
        if (!(Test-Path -LiteralPath $entry -PathType Leaf)) { return }
        $exe = Join-Path $dir 'node.exe'
        if (!(Test-Path -LiteralPath $exe)) { $exe = (Get-Command node.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source }
        if (!$exe) { return }
        $prefix = @($entry)
    }
    $help = & $exe @prefix mcp add --help 2>$null
    if ($LASTEXITCODE -eq 0 -and "$help" -match 'mcp add') {
        return @{ Exe = $exe; Prefix = $prefix }
    }
}

if ($Action -eq 'detect') {
    $mask = 10
    try { if (Find-Client codex) { $mask += 1 } } catch {}
    try { if (Find-Client claude) { $mask += 2 } } catch {}
    exit $mask
}
$client = Find-Client $Action
if (!$client) { exit 1 }
$exe = $client.Exe
$prefix = $client.Prefix
$root = Get-Item -LiteralPath $Folder
if (!$root.PSIsContainer -or $root.PSProvider.Name -ne 'FileSystem' -or !(Test-Path -LiteralPath $Agent -PathType Leaf)) { exit 1 }
if ($Action -eq 'codex') {
    # Codex add can replace a server; refuse on a collision or an unreadable list.
    $json = & $exe @prefix mcp list --json
    if ($LASTEXITCODE -ne 0 -or ($json -join '') -notmatch '^\s*\[') { exit 1 }
    $servers = ($json -join [Environment]::NewLine) | ConvertFrom-Json
    if ($servers.name -contains 'atlas') { exit 2 }
    & $exe @prefix mcp add atlas -- $Agent $root.FullName | Out-Null
} else {
    # Claude Code refuses duplicate user entries itself. No project config is modified.
    & $exe @prefix mcp add --scope user atlas -- $Agent $root.FullName | Out-Null
}
if ($LASTEXITCODE -ne 0) { exit 1 }
exit 0
