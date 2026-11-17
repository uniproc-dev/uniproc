param([string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')))
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$preparation = Join-Path $GuineaRoot 'scratchpads/monitor-adapter'
$inputs = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'monitor-adapter-prepare-files.json') -Raw | ConvertFrom-Json
$files = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'monitor-adapter-files.json') -Raw | ConvertFrom-Json
$adapter = Join-Path $GuineaRoot 'target/early-guinea-winui-0362-monitor'

foreach ($entry in $inputs.PSObject.Properties) {
    if ((Get-FileHash -LiteralPath (Join-Path $preparation $entry.Name)).Hash -ne $entry.Value) {
        throw "The monitor adapter preparation changed: $($entry.Name)"
    }
}

if (-not (Test-Path -LiteralPath $adapter)) {
    & (Join-Path $PSScriptRoot 'prepare-adapter.ps1') -GuineaRoot $GuineaRoot
    if ($LASTEXITCODE -ne 0) { throw 'Preparing the monitor adapter baseline failed.' }
    & (Join-Path $preparation 'prepare.ps1') -ReactorPath (Join-Path $workspace 'target/monitor-panel-reactor')
    if ($LASTEXITCODE -ne 0) { throw 'Preparing the monitor adapter failed.' }
}

foreach ($entry in $files.PSObject.Properties) {
    if ((Get-FileHash -LiteralPath (Join-Path $adapter $entry.Name)).Hash -ne $entry.Value) {
        throw "The monitor adapter changed: $($entry.Name)"
    }
}

Write-Output "Validated monitor adapter: $adapter"
