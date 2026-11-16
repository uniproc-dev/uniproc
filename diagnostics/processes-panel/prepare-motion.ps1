param([string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')))
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$source = Join-Path $GuineaRoot 'target/aa-panel-reactor'
$destination = Join-Path $workspace 'target/motion-panel-reactor'
$files = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'motion-files.json') -Raw | ConvertFrom-Json
if (Test-Path -LiteralPath $destination) {
    foreach ($entry in $files) {
        if ((Get-FileHash -LiteralPath (Join-Path $destination $entry.Path)).Hash -ne $entry.Patched) { throw "Unexpected motion source: $($entry.Path)" }
    }
    Write-Output "Validated motion fork retained: $destination"
    exit 0
}
foreach ($entry in $files) {
    if ((Get-FileHash -LiteralPath (Join-Path $source $entry.Path)).Hash -ne $entry.Base) { throw "Unexpected motion baseline: $($entry.Path)" }
}
New-Item -ItemType Directory -Path $destination | Out-Null
Copy-Item -LiteralPath (Join-Path $source 'src'),(Join-Path $source 'assets') -Destination $destination -Recurse
Copy-Item -LiteralPath (Join-Path $source 'Cargo.toml'),(Join-Path $source 'readme.md') -Destination $destination
foreach ($entry in $files) {
    $path = Join-Path $destination $entry.Path
    [IO.File]::WriteAllText($path, [IO.File]::ReadAllText($path).Replace("`r`n", "`n"), [Text.UTF8Encoding]::new($false))
}
git -C $workspace apply --ignore-space-change --directory=target/motion-panel-reactor (Join-Path $PSScriptRoot 'reactor-motion.patch')
if ($LASTEXITCODE -ne 0) { throw 'Applying native panel motion failed.' }
foreach ($entry in $files) {
    if ((Get-FileHash -LiteralPath (Join-Path $destination $entry.Path)).Hash -ne $entry.Patched) { throw "Patched motion source mismatch: $($entry.Path)" }
}
