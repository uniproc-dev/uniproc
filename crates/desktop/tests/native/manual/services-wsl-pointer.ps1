[CmdletBinding(DefaultParameterSetName = 'Run')]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('ServicesLayout', 'ServicesMenu', 'ServicesOperations', 'WslVisible', 'WslMinimized')]
    [string]$Case,
    [Parameter(Mandatory = $true, ParameterSetName = 'Run')][string]$Executable,
    [Parameter(ParameterSetName = 'Run')][switch]$ConfirmIsolatedSession,
    [Parameter(Mandatory = $true, ParameterSetName = 'Verify')][string]$VerifyTranscript
)

$ErrorActionPreference = 'Stop'

function Assert-Transcript([string[]]$Lines) {
    $actions = @($Lines | Where-Object { $_ -cnotlike "panel`t*" })
    $expected = switch ($Case) {
        'ServicesLayout' {
            "report`trename-beta"
        }
        'ServicesMenu' {
            "request`trestart`trunning"
            "reply`trestart`trunning`t0"
            "request`tstart`tstopped"
            "reply`tstart`tstopped`t0"
            "shell`tFileProperties`tC:\Service Fixtures\host.exe"
        }
        'ServicesOperations' {
            foreach ($service in @('alpha', 'beta', 'gamma', 'Audiosrv')) { "request`tstop`t$service" }
            "reply`tstop`talpha`t0"
            "reply`tstop`tbeta`t0"
            "reply`tstop`tgamma`t0"
            "reply`tstop`tAudiosrv`t170"
        }
        default { 'scanned' }
    }
    if (($actions -join "`n") -cne ($expected -join "`n")) {
        throw "Unexpected $Case transcript. Expected [$($expected -join ', ')], got [$($actions -join ', ')]"
    }

    if ($Case -eq 'ServicesOperations') {
        $panel = @($Lines | Where-Object { $_ -clike "panel`t*" })
        $states = @(
            "0`ttrue", "1`ttrue", "2`ttrue", "3`ttrue", "4`ttrue",
            "4`tfalse", "4`ttrue", "3`ttrue", "2`ttrue", "1`ttrue", "0`ttrue"
        )
        $next = 0
        foreach ($state in $panel) {
            if ($state -ceq "panel`t$($states[$next])") { $next++ }
            if ($next -eq $states.Count) { break }
        }
        if ($next -ne $states.Count) {
            throw "Missing panel state '$($states[$next])'. Observed [$($panel -join ', ')]"
        }
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Verify') {
    Assert-Transcript @(Get-Content -LiteralPath $VerifyTranscript)
    Write-Output "PASS $Case fixture transcript"
    return
}

if (!$ConfirmIsolatedSession -or ![Environment]::UserInteractive -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run this explicitly from an unlocked isolated interactive Windows test session or VM.'
}

$path = (Resolve-Path -LiteralPath $Executable).Path
$fixture = $null
$control = Join-Path ([IO.Path]::GetTempPath()) "uniproc-pointer-$([Guid]::NewGuid().ToString('N'))"
$null = [IO.Directory]::CreateDirectory($control)
$log = Join-Path $control 'actions.tsv'
$scan = Join-Path $control 'scan.txt'
$trace = Join-Path $control 'services-trace.tsv'
$services = $Case.StartsWith('Services')
$previous = @{}
$settings = @{
    UNIPROC_NATIVE_UI_TEST = $(if ($services) { 'services-pointer' } else { 'wsl' })
    UNIPROC_NATIVE_UI_ROUTE = $(if ($services) { 'Services' } else { 'Wsl' })
    UNIPROC_NATIVE_UI_LOG = $log
    UNIPROC_NATIVE_UI_TRACE = $(if ($Case -eq 'ServicesLayout') { $trace } else { $null })
    UNIPROC_SERVICES_POINTER_CASE = $Case
    UNIPROC_SERVICES_POINTER_CONTROL = $control
    UNIPROC_WSL_SCAN_FILE = $scan
}

try {
    [IO.File]::WriteAllText($log, '')
    [IO.File]::WriteAllText($scan, '')
    [IO.File]::WriteAllText($trace, '')
    foreach ($name in $settings.Keys) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
    }

    $fixture = Start-Process -FilePath $path -PassThru
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 100
        $fixture.Refresh()
        if ($fixture.HasExited) { throw "The fixture exited with code $($fixture.ExitCode)" }
    } until ($fixture.MainWindowHandle -ne [IntPtr]::Zero -or $deadline.Elapsed.TotalSeconds -ge 10)
    if ($fixture.MainWindowTitle -cne 'Uniproc native UI test') {
        throw 'The process did not open the native fixture window'
    }

    Write-Host "Complete $Case in services-wsl-pointer.md before closing the fixture."
    Write-Host "Control directory: $control"
    Write-Host "Actions journal: $log"
    while (!$fixture.WaitForExit(1000)) {}
    if ($fixture.ExitCode -ne 0) { throw "The fixture exited with code $($fixture.ExitCode)" }

    $transcript = if ($services) { $log } else { $scan }
    $lines = @(Get-Content -LiteralPath $transcript)
    $lines | Write-Output
    Assert-Transcript $lines
    if ((Read-Host 'Enter PASS only if every visual and interaction check in the case passed') -cne 'PASS') {
        throw "$Case failed the operator checks"
    }
    Write-Output "PASS $Case operator checks and fixture transcript"
} finally {
    try {
        if ($fixture -and !$fixture.HasExited) {
            $fixture.Kill()
            if (!$fixture.WaitForExit(5000)) { Write-Warning 'The fixture did not stop' }
        }
    } finally {
        foreach ($name in $previous.Keys) {
            [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
        }
        foreach ($file in @(
            'actions.tsv', 'scan.txt', 'services-trace.tsv', 'rename-beta',
            'reply-alpha', 'reply-beta', 'reply-gamma', 'reply-Audiosrv'
        )) {
            $item = Join-Path $control $file
            if (Test-Path -LiteralPath $item -PathType Leaf) { Remove-Item -LiteralPath $item }
        }
        [IO.Directory]::Delete($control)
    }
}
