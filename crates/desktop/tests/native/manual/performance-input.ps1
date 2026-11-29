param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][ValidateSet('Kernel', 'Participant', 'Disk')][string]$Case,
    [Parameter(Mandatory = $true)][string]$UiaHelpers,
    [switch]$IsolatedTestSession
)

$ErrorActionPreference = 'Stop'
if (!$IsolatedTestSession -or !$([Environment]::UserInteractive) -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run explicitly in a disposable interactive Windows VM or isolated test session.'
}
. (Resolve-Path -LiteralPath $UiaHelpers).Path
. (Join-Path $PSScriptRoot '..\action-log.ps1')

$step = [IO.Path]::GetTempFileName()
$log = [IO.Path]::GetTempFileName()
$fixture = $null
$previous = @{}
$settings = @{
    UNIPROC_NATIVE_UI_TEST = $(if ($Case -eq 'Disk') { 'performance-disk-input' } else { 'performance-input' })
    UNIPROC_NATIVE_UI_ROUTE = 'Performance'
    UNIPROC_NATIVE_PERFORMANCE_CONTROL_FILE = $step
    UNIPROC_NATIVE_UI_LOG = $log
}
$processMark = 'ui::pages::processes::marks::ProcessesMark::'
$performanceMark = 'ui::pages::performance::marks::PerformanceMark::'
$propertiesCall = 'shell' + "`t" + 'FileProperties("C:\\fixture\\fixture-worker.exe")'

function Wait-Check([string]$Description, [scriptblock]$Read) {
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($fixture.HasExited) { throw "Fixture exited while waiting for $Description" }
        $result = & $Read
        if ($result) { return $result }
        Start-Sleep -Milliseconds 100
    } while ($deadline.Elapsed.TotalMinutes -lt 3)
    throw "Timed out waiting for $Description"
}

function Wait-Log([string]$Line) {
    $null = Wait-Check $Line { (Read-ActionLog $log) -ccontains $Line }
}

function Wait-Menu([string]$Mark) {
    Wait-Check $Mark { Find-ById $window "$processMark$Mark" }
}

function Wait-MenuClosed([string]$Mark) {
    $null = Wait-Check "$Mark to close" { !(Find-ById $window "$processMark$Mark") }
}

function Assert-NoMenu([string]$Mark) {
    if (Find-ById $window "$processMark$Mark") { throw "Unexpected menu item $Mark" }
}

try {
    foreach ($name in $settings.Keys) {
        $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $settings[$name], 'Process')
    }
    $fixture = Start-Process -FilePath (Resolve-Path -LiteralPath $Executable).Path -PassThru
    $window = Wait-Check 'native test window' {
        $fixture.Refresh()
        if ($fixture.MainWindowHandle -ne [IntPtr]::Zero) {
            [System.Windows.Automation.AutomationElement]::FromHandle($fixture.MainWindowHandle)
        }
    }
    $title = if ($Case -eq 'Disk') { 'Uniproc Performance Disk fixture' } else { 'Uniproc native UI test' }
    if ($window.Current.Name -ne $title) { throw "Unexpected fixture window '$($window.Current.Name)'" }

    switch ($Case) {
        'Disk' {
            $null = Wait-Check 'the disk row and file' {
                (Find-ByName $window 'disk-fixture.exe') -and (Find-ByName $window 'disk-fixture.bin')
            }
            Write-Host 'Click blank background inside the disk-fixture.exe process row.'
            Wait-Log "disk`tprocess`tSome(12)`tfalse"
            Write-Host 'Click the colored stripe in the disk-fixture.bin file History cell.'
            Wait-Log "disk`tfile`tSome(12)`tC:\fixture\disk-fixture.bin`tfalse"
        }
        'Kernel' {
            $null = Wait-Check 'CPU Overview' { Find-ByName $window 'Performance input fixture' }
            Write-Host 'After the plot has advanced, right-click inside the CPU chart. Check menu alignment at the pointer.'
            $item = Wait-Check 'Show kernel times' { Find-ById $window "${performanceMark}KernelTimes" }
            Invoke-Element $item
            $null = Wait-Check 'CPU Overview after invoking the menu item' {
                !(Find-ById $window "${performanceMark}KernelTimes") -and
                    (Find-ByName $window 'Utilization') -and !(Find-ByName $window 'Peak')
            }
            Write-Host 'Check that the same chart shows a kernel layer below total utilization.'
        }
        'Participant' {
            $null = Wait-Check 'CPU Overview' { Find-ByName $window 'Performance input fixture' }
            Write-Host 'Select CPU Processes. Hover the fixture-worker.exe row then its band. Check linked highlighting.'
            $null = Wait-Check 'fixture-worker.exe' { Find-ByName $window 'fixture-worker.exe' }
            [IO.File]::WriteAllText($step, 'commands')
            Wait-Log "step`tcommands"
            [IO.File]::WriteAllText($step, 'freeze')
            $period = Wait-Check 'the composed inspection period' {
                Read-ActionLog $log | Where-Object { $_ -like "period`tSome*" } | Select-Object -Last 1
            }

            Write-Host 'Right-click fixture-worker.exe in the table.'
            $suspend = Wait-Menu 'MenuSuspendGroup'
            $null = Wait-Menu 'MenuProperties'
            Invoke-Element $suspend
            Wait-Log "rpc`tSuspend { pid: 10 }"
            Wait-Log "rpc`tSuspend { pid: 11 }"
            Wait-MenuClosed 'MenuSuspendGroup'
            Write-Host 'Reopen the menu for fixture-worker.exe.'
            Invoke-Element (Wait-Menu 'MenuPriority')
            Invoke-Element (Wait-Menu 'MenuPriorityHigh')
            Wait-Log "rpc`tSetPriority { pid: 10, priority: High }"
            Wait-Log "rpc`tSetPriority { pid: 11, priority: High }"
            Wait-MenuClosed 'MenuPriorityHigh'

            [IO.File]::WriteAllText($step, 'exited')
            Wait-Log "report`texited"
            Write-Host 'Reopen the menu for the now exited fixture-worker.exe.'
            $properties = Wait-Menu 'MenuProperties'
            Assert-NoMenu 'MenuEndGroup'
            Assert-NoMenu 'MenuSuspendGroup'
            Invoke-Element $properties
            $null = Wait-Check 'Properties request for the exited image' {
                (Read-ActionLog $log) -icontains $propertiesCall
            }
            Wait-MenuClosed 'MenuProperties'
            Write-Host 'Reopen the exited participant menu for Pin.'
            Invoke-Element (Wait-Menu 'MenuPin')
            Wait-MenuClosed 'MenuPin'
            Write-Host 'Reopen the exited participant menu for Unpin.'
            Invoke-Element (Wait-Menu 'MenuUnpin')
            Wait-MenuClosed 'MenuUnpin'
            Write-Host 'Reopen the exited participant menu once more.'
            $null = Wait-Menu 'MenuPin'
            $before = @(Read-ActionLog $log).Count
            Write-Host 'Activate a second window in the isolated session to dismiss the menu.'
            $null = Wait-Check 'real deactivation' {
                (Read-ActionLog $log | Select-Object -Skip $before) -ccontains "window`tdeactivated"
            }
            Wait-MenuClosed 'MenuPin'

            [IO.File]::WriteAllText($step, 'single')
            Wait-Log "report`tsingle"
            Write-Host 'Return to the fixture and right-click fixture-worker.exe.'
            $end = Wait-Menu 'MenuEndTask'
            Assert-NoMenu 'MenuEndGroup'
            Invoke-Element $end
            Wait-Log "rpc`tKill { pid: 10 }"
            Wait-Log "failure`tDenied"
            Write-Host 'Check that the access-denied TeachingTip is open and the inspection remains.'
        }
    }

    Write-Host 'Complete the visual checks before closing the fixture.'
    if (!$fixture.WaitForExit(180000)) { throw 'The fixture was not closed' }
    if ($fixture.ExitCode -ne 0) { throw "Fixture exited with code $($fixture.ExitCode)" }
    $lines = @(Read-ActionLog $log)
    switch ($Case) {
        'Disk' {
            $events = @($lines | Where-Object { $_ -like "disk`t*" })
            $expected = @("disk`tprocess`tSome(12)`tfalse", "disk`tfile`tSome(12)`tC:\fixture\disk-fixture.bin`tfalse")
            if (($events -join '|') -cne ($expected -join '|')) { throw "Unexpected Disk actions [$events]" }
        }
        'Kernel' {
            $demand = @($lines | Where-Object { $_ -like "demand`t*" })
            if ($demand.Count -ne 1 -or $demand[0] -cne "demand`tfalse") { throw "Unexpected CPU demand [$demand]" }
        }
        'Participant' {
            $calls = @($lines | Where-Object { $_ -like "rpc`t*" } | Sort-Object)
            $expected = @(
                "rpc`tSuspend { pid: 10 }", "rpc`tSuspend { pid: 11 }",
                "rpc`tSetPriority { pid: 10, priority: High }", "rpc`tSetPriority { pid: 11, priority: High }",
                "rpc`tKill { pid: 10 }"
            ) | Sort-Object
            if (($calls -join '|') -cne ($expected -join '|')) { throw "Unexpected participant actions [$calls]" }
            $shellCalls = @($lines | Where-Object { $_ -like "shell`t*" })
            if ($shellCalls.Count -ne 1 -or $shellCalls[0] -ine $propertiesCall) {
                throw "Unexpected shell actions [$shellCalls]"
            }
            $periods = @($lines | Where-Object { $_ -like "period`t*" })
            if ($periods.Count -ne 1 -or $periods[0] -cne $period) { throw "The inspected period changed [$periods]" }
        }
    }
    if ((Read-Host 'Enter PASS if the requested visual checks passed') -cne 'PASS') {
        throw "The $Case visual checks did not pass"
    }
    Write-Output "PASS Performance $Case"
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
        Remove-Item -LiteralPath $step, $log
    }
}
