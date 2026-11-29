param([string]$Filter = '', [switch]$ConstructionProbe)
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-motion.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the native motion baseline failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-compact.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing native compact preferences failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-corners.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing native transparent panel corners failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-shortcuts.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel toggling failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-monitor.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel monitor selection failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-adapter.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the matching Guinea adapter failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-monitor-adapter.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the monitor adapter failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-retained.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing retained panel content failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-edge.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel edge motion failed.' }
$reactor = (Join-Path $workspace 'target/edge-panel-reactor').Replace('\', '/')
$adapter = (Join-Path $workspace '../guinea/target/early-guinea-winui-0362-monitor').Replace('\', '/')
$lock = Join-Path $workspace 'Cargo.lock'
$savedLock = [IO.File]::ReadAllBytes($lock)
$previousIncremental = $env:CARGO_INCREMENTAL
Push-Location $workspace
try {
    $env:CARGO_INCREMENTAL = '0'
    $testArgs = @('test', '--workspace', '--features', 'desktop/panel-preview', '--config', ('patch.crates-io.windows-reactor-pre.path="' + $reactor + '"'), '--config', ('patch.crates-io.guinea-winui.path="' + $adapter + '"'))
    if ($ConstructionProbe) {
        $testArgs += @('repeated_reports_and_resorting_skip_unchanged_process_cells', '--', '--ignored', '--nocapture', '--test-threads=1')
    } elseif ($Filter) {
        $testArgs += $Filter
    }
    cargo @testArgs
    if ($LASTEXITCODE -ne 0) { throw 'Repeater checks failed.' }
} finally {
    [IO.File]::WriteAllBytes($lock, $savedLock)
    $env:CARGO_INCREMENTAL = $previousIncremental
    Pop-Location
}
