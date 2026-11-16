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
$acrylic = Join-Path $GuineaRoot 'scratchpads/panel-acrylic'
if ((Get-FileHash -LiteralPath (Join-Path $acrylic 'reactor-acrylic.patch') -Algorithm SHA256).Hash -ne 'A572E8114CE07807326AF4A5262C5FB927C3971DF37439AC9BA363AFCC7CDA0F') {
    throw 'The bounded acrylic patch changed; validate it before updating this preview.'
}
& (Join-Path $acrylic 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing bounded acrylic failed.' }
$keyed = Join-Path $GuineaRoot 'scratchpads/keyed-windows'
if ((Get-FileHash -LiteralPath (Join-Path $keyed 'adapter-keyed.patch') -Algorithm SHA256).Hash -ne '064042861EF63A74D33E782AE13922AFA35D1C2EE7392A7460610ACF934C050D') {
    throw 'The named window adapter changed; validate it before updating this preview.'
}
& (Join-Path $keyed 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing named windows failed.' }
$reactor = (Join-Path $GuineaRoot 'target/panel-acrylic-reactor').Replace('\', '/')
$patch = 'patch.crates-io.windows-reactor-pre.path="' + $reactor + '"'
$adapter = (Join-Path $GuineaRoot 'target/keyed-guinea-winui').Replace('\', '/')
$adapterPatch = 'patch.crates-io.guinea-winui.path="' + $adapter + '"'
$lock = Join-Path $workspace 'Cargo.lock'
$originalLock = [IO.File]::ReadAllBytes($lock)
$previousIncremental = $env:CARGO_INCREMENTAL
Push-Location $workspace
try {
    $env:CARGO_INCREMENTAL = '0'
    cargo build -p desktop --features 'panel-preview,windows-reactor/panel-probe-no-activate' --config $patch --config $adapterPatch
    if ($LASTEXITCODE -ne 0) { throw 'Building the Processes panel failed.' }
} finally {
    [IO.File]::WriteAllBytes($lock, $originalLock)
    $env:CARGO_INCREMENTAL = $previousIncremental
    Pop-Location
}
