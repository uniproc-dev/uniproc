param([string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')))
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$prepare = Join-Path $GuineaRoot 'scratchpads/animated-panel/prepare.ps1'
if (-not (Test-Path -LiteralPath $prepare)) { throw "Missing panel host preparation script: $prepare" }
$hostPatch = Join-Path $GuineaRoot 'scratchpads/animated-panel/reactor-panel.patch'
$expectedHash = '237E7656DFA3609881408347B41A7C9D596912E8086C9652FE5DADCE33B55F1E'
if ((Get-FileHash -LiteralPath $hostPatch -Algorithm SHA256).Hash -ne $expectedHash) {
    throw 'The experimental panel patch changed; validate it before updating this preview.'
}
& $prepare
if ($LASTEXITCODE -ne 0) { throw 'Preparing the experimental panel host failed.' }
$reactor = (Join-Path $GuineaRoot 'target/panel-reactor').Replace('\', '/')
$patch = 'patch.crates-io.windows-reactor-pre.path="' + $reactor + '"'
$lock = Join-Path $workspace 'Cargo.lock'
$originalLock = [IO.File]::ReadAllBytes($lock)
$previousIncremental = $env:CARGO_INCREMENTAL
Push-Location $workspace
try {
    $env:CARGO_INCREMENTAL = '0'
    cargo build -p desktop --features 'panel-preview,windows-reactor/panel-probe-no-activate' --config $patch
    if ($LASTEXITCODE -ne 0) { throw 'Building the Processes panel failed.' }
} finally {
    [IO.File]::WriteAllBytes($lock, $originalLock)
    $env:CARGO_INCREMENTAL = $previousIncremental
    Pop-Location
}
