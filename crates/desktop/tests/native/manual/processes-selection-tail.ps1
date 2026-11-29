param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][string]$TestComputer,
    [Parameter(Mandatory = $true)][ValidateSet('Ctrl', 'Positions', 'Exited', 'Pins', 'Tree')][string]$Case
)

$ErrorActionPreference = 'Stop'
if ($env:COMPUTERNAME -ine $TestComputer -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run this case in the explicitly named, interactive test VM.'
}
$model = Get-CimInstance Win32_ComputerSystem
if ("$($model.Manufacturer) $($model.Model)" -notmatch '(?i)virtual machine|vmware|virtualbox|qemu|kvm|parallels') {
    throw 'A separate Windows test VM is required for Processes selection checks.'
}

$path = (Resolve-Path -LiteralPath $Executable).Path
$log = [IO.Path]::GetTempFileName()
$step = [IO.Path]::GetTempFileName()
$previous = @{}
$settings = @{
    UNIPROC_NATIVE_UI_TEST = 'processes-pointer'
    UNIPROC_NATIVE_UI_ROUTE = 'Processes'
    UNIPROC_NATIVE_UI_LOG = $log
    UNIPROC_PROCESSES_POINTER_STEP = $step
    UNIPROC_PROCESSES_TREE_FIXTURE = $(if ($Case -eq 'Tree') { '1' } else { '0' })
}
$fixture = $null
try {
    [IO.File]::WriteAllText($step, 'base')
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
    } until ($fixture.MainWindowHandle -ne [IntPtr]::Zero -or $deadline.Elapsed.TotalSeconds -ge 8)
    if ($fixture.MainWindowTitle -ne 'Uniproc native UI test') { throw 'The native fixture window did not open' }

    Write-Host "Follow the $Case case in processes-selection-tail.md, then close the fixture."
    Write-Host "Report control file: $step"
    Write-Host "Action log: $log"
    while (!$fixture.WaitForExit(1000)) {}
    if ($fixture.ExitCode -ne 0) { throw "The fixture exited with code $($fixture.ExitCode)" }
    if ((Read-Host 'Enter PASS only if every check for this case passed') -cne 'PASS') {
        throw "The Processes $Case case did not pass"
    }
    Write-Output "PASS Processes $Case confirmed by the operator"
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
        Remove-Item -LiteralPath $log, $step
    }
}
