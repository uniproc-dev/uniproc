$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$baseline = Join-Path $workspace 'target/monitor-panel-reactor'
$fork = Join-Path $workspace 'target/timing-panel-reactor'
$panel = 'src/native/winui/window/panel.rs'

if ((Get-FileHash -LiteralPath (Join-Path $baseline $panel)).Hash -ne 'D202CABD3B3D0D01EA794B04F8C1688121CF13929AD218E33884882DE50E2C53') {
    throw 'The timing probe needs the validated monitor baseline.'
}

if (-not (Test-Path -LiteralPath $fork)) {
    New-Item -ItemType Directory -Path $fork | Out-Null
    Copy-Item -LiteralPath (Join-Path $baseline 'src'), (Join-Path $baseline 'assets') -Destination $fork -Recurse
    Copy-Item -LiteralPath (Join-Path $baseline 'Cargo.toml'), (Join-Path $baseline 'readme.md') -Destination $fork
    git -C $workspace apply --ignore-space-change --directory=target/timing-panel-reactor (Join-Path $PSScriptRoot 'reactor-timing.patch')
    if ($LASTEXITCODE -ne 0) { throw 'Applying the native timing probe failed.' }
}

if ((Get-FileHash -LiteralPath (Join-Path $fork $panel)).Hash -ne '5313635865416E669330DFA4260C921C43D8194BB066D1F06D23835B0D2295C9') {
    throw 'The native timing probe changed.'
}

$savedLock = [IO.File]::ReadAllBytes((Join-Path $workspace 'Cargo.lock'))
$previousIncremental = $env:CARGO_INCREMENTAL
$previousLink = $env:_LINK_
Push-Location $workspace
try {
    $env:CARGO_INCREMENTAL = '0'
    $env:_LINK_ = '/DEBUG:FULL'
    $buildArgs = @('rustc', '-p', 'desktop', '--bin', 'uniproc', '--features', 'panel-preview',
        '--config', ('patch.crates-io.windows-reactor-pre.path="' + $fork.Replace('\', '/') + '"'),
        '--config', 'patch.crates-io.guinea-winui.path="D:/projects/guinea/target/early-guinea-winui-0362-monitor"')
    foreach ($package in @('desktop', 'domain', 'ui', 'context', 'guinea-core', 'guinea-app', 'guinea-winui', 'windows-reactor-pre')) {
        $buildArgs += @('--config', ('profile.dev.package.' + $package + '.debug=1'))
    }
    $pdb = Join-Path $workspace 'target/debug/uniproc-timing.pdb'
    $buildArgs += @('--', '-C', 'debuginfo=2', '-C', 'strip=none', '-C', ('link-arg=/PDB:' + $pdb))
    cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw 'Building the timing probe failed.' }

    $bin = Join-Path $workspace 'target/window-timing/bin'
    New-Item -ItemType Directory -Path $bin -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $workspace 'target/debug/uniproc.exe'), $pdb -Destination $bin
} finally {
    [IO.File]::WriteAllBytes((Join-Path $workspace 'Cargo.lock'), $savedLock)
    $env:CARGO_INCREMENTAL = $previousIncremental
    $env:_LINK_ = $previousLink
    Pop-Location
}
