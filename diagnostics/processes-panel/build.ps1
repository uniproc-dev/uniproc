param(
    [string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')),
    [switch]$Release
)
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
$early = Join-Path $GuineaRoot 'scratchpads/panel-host'
foreach ($entry in @(@('reactor-early-host.patch','6A396F036E08EA813D49C46D960A3B2D705C9FE47B23FC2277FB33932BE58883'), @('adapter-early-host.patch','582CD12042BCCD2D1A167A0C55815A1C1531844F369DD77A5EAEB3FA7AAE627F'))) {
    if ((Get-FileHash -LiteralPath (Join-Path $early $entry[0]) -Algorithm SHA256).Hash -ne $entry[1]) {
        throw 'The early panel host changed; validate it before updating this preview.'
    }
}
& (Join-Path $early 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the early panel host failed.' }
$material = Join-Path $GuineaRoot 'scratchpads/panel-material'
if ((Get-FileHash -LiteralPath (Join-Path $material 'reactor-material.patch') -Algorithm SHA256).Hash -ne 'DDE1C40FEAA5C6A07324D0609102D35523966597180AF75628D7AA8E434A3260') {
    throw 'The panel material changed; validate it before updating this preview.'
}
& (Join-Path $material 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the panel material failed.' }
$shadow = Join-Path $GuineaRoot 'scratchpads/panel-shadow'
if ((Get-FileHash -LiteralPath (Join-Path $shadow 'reactor-shadow.patch') -Algorithm SHA256).Hash -ne '78ACE9C8A320F8F472F48B1A6884AD576B62493550D0D3D90E5D7849A18E4590') {
    throw 'The panel shadow changed; validate it before updating this preview.'
}
& (Join-Path $shadow 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the panel shadow failed.' }
$frame = Join-Path $GuineaRoot 'scratchpads/panel-frame'
if ((Get-FileHash -LiteralPath (Join-Path $frame 'reactor-frame.patch') -Algorithm SHA256).Hash -ne '9FC591D0242A0199700D1ED8EA0962AB2D9460BC8168277BD09A167E7BCAC43A') {
    throw 'The panel frame changed; validate it before updating this preview.'
}
& (Join-Path $frame 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing the panel frame failed.' }
$aa = Join-Path $GuineaRoot 'scratchpads/panel-aa'
if ((Get-FileHash -LiteralPath (Join-Path $aa 'reactor-aa.patch') -Algorithm SHA256).Hash -ne 'D8AD2AC9266237B0DA32E09D2306FE2ED1B1A4D0702AF3C300A89A176F067C0B') {
    throw 'The panel antialiasing patch changed; validate it before updating this preview.'
}
& (Join-Path $aa 'prepare.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel antialiasing failed.' }
$motionPatch = Join-Path $PSScriptRoot 'reactor-motion.patch'
if ((Get-FileHash -LiteralPath $motionPatch -Algorithm SHA256).Hash -ne 'FC023F1736126E1308435241D1A681D9C6CB3649BBD6D6C04F6E8B7BBD95DF48') {
    throw 'The panel motion patch changed; validate it before updating this preview.'
}
& (Join-Path $PSScriptRoot 'prepare-motion.ps1') -GuineaRoot $GuineaRoot
if ($LASTEXITCODE -ne 0) { throw 'Preparing native panel motion failed.' }
& (Join-Path $PSScriptRoot 'prepare-compact.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing compact native preferences failed.' }
& (Join-Path $PSScriptRoot 'prepare-corners.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing transparent panel corners failed.' }
& (Join-Path $PSScriptRoot 'prepare-shortcuts.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel toggling failed.' }
& (Join-Path $PSScriptRoot 'prepare-monitor.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel monitor selection failed.' }
& (Join-Path $PSScriptRoot 'prepare-adapter.ps1') -GuineaRoot $GuineaRoot
if ($LASTEXITCODE -ne 0) { throw 'Preparing the matching Guinea adapter failed.' }
& (Join-Path $PSScriptRoot 'prepare-monitor-adapter.ps1') -GuineaRoot $GuineaRoot
if ($LASTEXITCODE -ne 0) { throw 'Preparing the monitor adapter failed.' }
& (Join-Path $PSScriptRoot 'prepare-retained.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing retained panel content failed.' }
& (Join-Path $PSScriptRoot 'prepare-edge.ps1')
if ($LASTEXITCODE -ne 0) { throw 'Preparing panel edge motion failed.' }
$reactor = (Join-Path $workspace 'target/edge-panel-reactor').Replace('\', '/')
$patch = 'patch.crates-io.windows-reactor-pre.path="' + $reactor + '"'
$adapter = (Join-Path $GuineaRoot 'target/early-guinea-winui-0362-monitor').Replace('\', '/')
$adapterPatch = 'patch.crates-io.guinea-winui.path="' + $adapter + '"'
$lock = Join-Path $workspace 'Cargo.lock'
$originalLock = [IO.File]::ReadAllBytes($lock)
$previousIncremental = $env:CARGO_INCREMENTAL
Push-Location $workspace
try {
    $env:CARGO_INCREMENTAL = '0'
    $buildArgs = @('build', '-p', 'desktop', '--bin', 'uniproc', '--features', 'panel-preview', '--config', $patch, '--config', $adapterPatch)
    if ($Release) { $buildArgs += '--release' }
    cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw 'Building the Processes panel failed.' }
} finally {
    [IO.File]::WriteAllBytes($lock, $originalLock)
    $env:CARGO_INCREMENTAL = $previousIncremental
    Pop-Location
}
