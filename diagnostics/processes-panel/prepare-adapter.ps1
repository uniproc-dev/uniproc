param([string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')))
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$preparation = Join-Path $GuineaRoot 'scratchpads/early-adapter-0361'
$inputs = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'adapter-prepare-files.json') -Raw | ConvertFrom-Json
$files = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'adapter-files.json') -Raw | ConvertFrom-Json
$adapter = Join-Path $GuineaRoot 'target/early-guinea-winui-0362-toggle'

foreach ($entry in $inputs.PSObject.Properties) {
    if ((Get-FileHash -LiteralPath (Join-Path $preparation $entry.Name)).Hash -ne $entry.Value) {
        throw "The compact window adapter preparation changed: $($entry.Name)"
    }
}

if (-not (Test-Path -LiteralPath $adapter)) {
    if (-not (Test-Path -LiteralPath (Join-Path $GuineaRoot 'target/early-guinea-winui-0362'))) {
        & (Join-Path $preparation 'prepare.ps1') -Version '0.36.2'
        if ($LASTEXITCODE -ne 0) { throw 'Preparing the matching Guinea adapter failed.' }
    }
    & (Join-Path $preparation 'prepare-toggle.ps1') -Version '0.36.2' -ReactorPath (Join-Path $workspace 'target/shortcuts-panel-reactor')
    if ($LASTEXITCODE -ne 0) { throw 'Preparing panel toggling failed.' }
}

foreach ($entry in $files.PSObject.Properties) {
    if ((Get-FileHash -LiteralPath (Join-Path $adapter $entry.Name)).Hash -ne $entry.Value) {
        throw "The matching compact window adapter changed: $($entry.Name)"
    }
}

Write-Output "Validated compact window adapter: $adapter"
