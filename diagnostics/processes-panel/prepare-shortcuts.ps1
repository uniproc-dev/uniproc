param([string]$Destination = '')
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$source = Join-Path $workspace 'target/corner-panel-reactor'
$destination = if ($Destination) { [IO.Path]::GetFullPath($Destination) } else { Join-Path $workspace 'target/shortcuts-panel-reactor' }
$patch = Join-Path $PSScriptRoot 'reactor-shortcuts.patch'
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'shortcut-files.json') -Raw | ConvertFrom-Json

if (-not $destination.StartsWith((Join-Path $workspace 'target/'), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The shortcut native fork must stay inside this workspace target directory.'
}

if ((Get-FileHash -LiteralPath $patch).Hash -ne $manifest.Patch) {
    throw 'The native shortcut patch changed; validate it before building.'
}

if (Test-Path -LiteralPath $destination) {
    foreach ($entry in $manifest.Files) {
        if ((Get-FileHash -LiteralPath (Join-Path $destination $entry.Path)).Hash -ne $entry.Patched) {
            throw "Unexpected shortcut native source: $($entry.Path)"
        }
    }

    Write-Output "Validated shortcut native fork retained: $destination"
    exit 0
}

foreach ($entry in $manifest.Files) {
    $path = Join-Path $source $entry.Path
    if ($entry.Base) {
        if ((Get-FileHash -LiteralPath $path).Hash -ne $entry.Base) { throw "Unexpected compact baseline: $($entry.Path)" }
    } elseif (Test-Path -LiteralPath $path) {
        throw "The new shortcut native file already exists: $($entry.Path)"
    }
}

New-Item -ItemType Directory -Path $destination | Out-Null
Copy-Item -LiteralPath (Join-Path $source 'src'), (Join-Path $source 'assets') -Destination $destination -Recurse
Copy-Item -LiteralPath (Join-Path $source 'Cargo.toml'), (Join-Path $source 'readme.md') -Destination $destination

foreach ($entry in $manifest.Files | Where-Object Base) {
    $path = Join-Path $destination $entry.Path
    [IO.File]::WriteAllText($path, [IO.File]::ReadAllText($path).Replace("`r`n", "`n"), [Text.UTF8Encoding]::new($false))
}

$relative = [IO.Path]::GetRelativePath($workspace, $destination).Replace('\', '/')
git -C $workspace apply --check --ignore-space-change --directory=$relative $patch
if ($LASTEXITCODE -ne 0) { throw 'The shortcut native patch does not match the compact baseline.' }

git -C $workspace apply --ignore-space-change --directory=$relative $patch
if ($LASTEXITCODE -ne 0) { throw 'Applying shortcut native placement failed.' }

foreach ($entry in $manifest.Files) {
    $path = Join-Path $destination $entry.Path
    [IO.File]::WriteAllText($path, [IO.File]::ReadAllText($path).Replace("`r`n", "`n"), [Text.UTF8Encoding]::new($false))
    if ((Get-FileHash -LiteralPath $path).Hash -ne $entry.Patched) {
        throw "Patched shortcut native source mismatch: $($entry.Path)"
    }
}
