param([string]$Destination = '')
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$source = Join-Path $workspace 'target/monitor-panel-reactor'
$destination = if ($Destination) { [IO.Path]::GetFullPath($Destination) } else { Join-Path $workspace 'target/retained-panel-reactor' }
$patch = Join-Path $PSScriptRoot 'reactor-retained.patch'
$manifest = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'retained-files.json') -Raw | ConvertFrom-Json

if (-not $destination.StartsWith((Join-Path $workspace 'target/'), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The retained native fork must stay inside this workspace target directory.'
}
if ((Get-FileHash -LiteralPath $patch).Hash -ne $manifest.Patch) { throw 'The retained native patch changed.' }

if (-not (Test-Path -LiteralPath $destination)) {
    foreach ($entry in $manifest.Files | Where-Object Base) {
        if ((Get-FileHash -LiteralPath (Join-Path $source $entry.Path)).Hash -ne $entry.Base) { throw "Unexpected native baseline: $($entry.Path)" }
    }
    New-Item -ItemType Directory -Path $destination | Out-Null
    Copy-Item -LiteralPath (Join-Path $source 'src'), (Join-Path $source 'assets') -Destination $destination -Recurse
    Copy-Item -LiteralPath (Join-Path $source 'Cargo.toml'), (Join-Path $source 'readme.md') -Destination $destination
    $relative = [IO.Path]::GetRelativePath($workspace, $destination).Replace('\', '/')
    git -C $workspace apply --ignore-space-change --directory=$relative $patch
    if ($LASTEXITCODE -ne 0) { throw 'Applying the retained native patch failed.' }
}

foreach ($entry in $manifest.Files) {
    $path = Join-Path $destination $entry.Path
    $original = [IO.File]::ReadAllText($path)
    $normalized = $original.Replace("`r`n", "`n")
    if ($original -cne $normalized) {
        [IO.File]::WriteAllText($path, $normalized, [Text.UTF8Encoding]::new($false))
    }
    if ((Get-FileHash -LiteralPath $path).Hash -ne $entry.Patched) { throw "Unexpected retained source: $($entry.Path)" }
}
Write-Output "Validated retained panel fork: $destination"
