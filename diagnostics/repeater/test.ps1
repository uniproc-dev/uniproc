param([string]$Filter = '', [switch]$ConstructionProbe)
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
& (Join-Path $PSScriptRoot 'prepare-tests.ps1')
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-motion.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the native motion baseline failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-compact.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing native compact preferences failed.' }
& (Join-Path $workspace 'diagnostics/processes-panel/prepare-corners.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing native transparent panel corners failed.' }
$reactor = (Join-Path $workspace 'target/corner-panel-reactor').Replace('\', '/')
$adapter = (Join-Path $workspace 'target/repeater-guinea-winui').Replace('\', '/')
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
