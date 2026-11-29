param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][ValidateSet('Rows', 'Exits')][string]$Case,
    [switch]$ConfirmFixtureFocus
)

$ErrorActionPreference = 'Stop'
if (!$ConfirmFixtureFocus) {
    throw 'Run this scenario explicitly on an unlocked interactive desktop with the test fixture focused.'
}
if ($env:SESSIONNAME -eq 'Services') { throw 'The manual fixture requires an interactive test session' }

$fixture = $null
$step = [IO.Path]::GetTempFileName()
$previous = @{}
$settings = @{
    UNIPROC_NATIVE_UI_TEST = 'activity'
    UNIPROC_NATIVE_UI_ROUTE = 'Activity'
    UNIPROC_ACTIVITY_EXITS_ONLY = $(if ($Case -eq 'Exits') { '1' } else { '0' })
    UNIPROC_NATIVE_ACTIVITY_UPDATE_FILE = $step
}

try {
    foreach ($name in $settings.Keys) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
    }

    $path = (Resolve-Path -LiteralPath $Executable).Path
    $fixture = Start-Process -FilePath $path -PassThru
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 100
        $fixture.Refresh()
        if ($fixture.HasExited) { throw "The Activity fixture exited with code $($fixture.ExitCode)" }
    } until ($fixture.MainWindowHandle -ne [IntPtr]::Zero -or $deadline.Elapsed.TotalSeconds -ge 8)
    if ($fixture.MainWindowTitle -ne 'Uniproc native UI test') {
        throw 'The process did not open the native Activity fixture window'
    }

    Write-Host "Complete the $Case checks in activity-pointer.md before closing the fixture."
    if ($Case -eq 'Rows') {
        Write-Host "The update file for the selection check is $step"
    }
    while (!$fixture.WaitForExit(1000)) {}
    if ($fixture.ExitCode -ne 0) { throw "The Activity fixture exited with code $($fixture.ExitCode)" }
    if ((Read-Host 'Enter PASS only if every check in the selected case passed') -cne 'PASS') {
        throw "The Activity $Case checks did not pass"
    }
    Write-Output "PASS Activity $Case checks confirmed by the operator"
} finally {
    try {
        if ($fixture -and !$fixture.HasExited) {
            $fixture.Kill()
            if (!$fixture.WaitForExit(5000)) { Write-Warning 'The Activity fixture did not stop' }
        }
    } finally {
        foreach ($name in $previous.Keys) {
            [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
        }
        Remove-Item -LiteralPath $step
    }
}
