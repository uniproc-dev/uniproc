param(
    [ValidatePattern('^[a-z][a-z-]*$')]
    [string]$Scenario = 'search',
    [string]$ToolsDirectory,
    [ValidateRange(1, 600)]
    [int]$TimeoutSeconds = 45,
    [switch]$PanelPreview
)

$ErrorActionPreference = 'Stop'
$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
$previousHelpers = $env:GUINEA_UIA_HELPERS
$scenarioFile = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "$Scenario.ps1")).Path
$fixtureDirectory = $null

Push-Location -LiteralPath $workspace
try {
    $json = cargo metadata --locked --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Could not resolve the Uniproc workspace' }
    $metadata = $json | ConvertFrom-Json
    $helpers = if ($ToolsDirectory) {
        (Resolve-Path -LiteralPath $ToolsDirectory).Path
    } else {
        $guinea = @($metadata.packages | Where-Object {
            $_.name -eq 'guinea' -and $_.source -like 'git+https://github.com/guinea-rs/guinea*'
        })
        if ($guinea.Count -ne 1) {
            throw 'Pass -ToolsDirectory pointing to tools\winui-tests in the pinned Guinea source checkout'
        }
        $guineaRoot = (Get-Item -LiteralPath $guinea[0].manifest_path).Directory.Parent.Parent.FullName
        Join-Path $guineaRoot 'tools\winui-tests'
    }
    $runner = Join-Path $helpers 'desktop.ps1'
    if (!(Test-Path -LiteralPath $runner -PathType Leaf)) {
        throw 'The Guinea test tools are missing the private desktop test runner'
    }
    $env:GUINEA_UIA_HELPERS = if ($previousHelpers) {
        (Resolve-Path -LiteralPath $previousHelpers).Path
    } else {
        Join-Path $helpers 'uia.ps1'
    }

    $targetName = if ($PanelPreview) { 'native-panel-tests' } else { 'native-ui-tests' }
    $target = Join-Path $metadata.target_directory $targetName
    $features = if ($PanelPreview) { 'native-ui-test,panel-preview' } else { 'native-ui-test' }
    cargo build --locked -p desktop --bin uniproc --features $features --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the Uniproc native UI test fixture' }

    $build = Join-Path $target 'debug'
    $runtimeBuild = if ($env:CARGO_BUILD_BUILD_DIR -or
        ($metadata.build_directory -and $metadata.build_directory -ne $metadata.target_directory)) {
        Join-Path $metadata.build_directory 'debug'
    } else {
        $build
    }
    if (!(Test-Path -LiteralPath (Join-Path $runtimeBuild 'Microsoft.WindowsAppRuntime.dll') -PathType Leaf)) {
        throw "The build did not stage the self-contained Windows App Runtime in $runtimeBuild"
    }
    $fixtureName = "fixture-$([Guid]::NewGuid().ToString('N'))"
    $fixtureDirectory = New-Item -ItemType Directory -Path (Join-Path $target $fixtureName)
    Copy-Item -LiteralPath (Join-Path $build 'uniproc.exe') -Destination $fixtureDirectory.FullName
    $setup = $metadata.packages | Where-Object { $_.name -eq 'windows-reactor-setup' }
    $runtime = Join-Path (Split-Path -Parent $setup.manifest_path) 'assets\runtime.txt'
    $entries = @(Get-Content -LiteralPath $runtime | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    $entries += 'Microsoft.Web.WebView2.Core.dll'
    foreach ($entry in $entries) {
        $source = Join-Path $runtimeBuild $entry
        if (Test-Path -LiteralPath $source) {
            Copy-Item -LiteralPath $source -Destination $fixtureDirectory.FullName -Recurse
        }
    }
    $fixture = Join-Path $fixtureDirectory.FullName 'uniproc.exe'
    $powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
    $arguments = @('-NoProfile', '-Mta', '-File', $runner, '-Executable', $fixture, '-Scenario', $scenarioFile)
    if ($TimeoutSeconds -ne 45) { $arguments += @('-TimeoutSeconds', $TimeoutSeconds.ToString()) }
    & $powershell @arguments
    if ($LASTEXITCODE -ne 0) { throw "The native $Scenario scenario failed" }
} finally {
    if ($fixtureDirectory -and $fixtureDirectory.Parent.FullName -eq $target -and
        $fixtureDirectory.Name -eq $fixtureName) {
        Remove-Item -LiteralPath $fixtureDirectory.FullName -Recurse -ErrorAction SilentlyContinue
    }
    Pop-Location
    $env:GUINEA_UIA_HELPERS = $previousHelpers
}
