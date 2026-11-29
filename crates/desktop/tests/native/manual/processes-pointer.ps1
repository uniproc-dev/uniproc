param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)]
    [ValidateSet('MultiSelect', 'Menu', 'Focus', 'Exit', 'Outline', 'Dismissal', 'GroupMenu', 'Priority',
        'Wheel', 'ServiceRefresh', 'EndTask')]
    [string]$Case,
    [switch]$ConfirmIsolatedSession
)

$ErrorActionPreference = 'Stop'
if (!$ConfirmIsolatedSession -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run this case explicitly from an unlocked interactive test session and confirm with -ConfirmIsolatedSession.'
}
$fixturePath = (Resolve-Path -LiteralPath $Executable).Path
if (!$env:GUINEA_UIA_HELPERS) { throw 'GUINEA_UIA_HELPERS must point to Guinea uia.ps1' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot '..\action-log.ps1')

Add-Type -Name WindowFocus -Namespace ProcessesFixture -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern System.IntPtr GetForegroundWindow();
'@

function Wait-Observation([string]$Instruction, [scriptblock]$Probe) {
    Write-Host $Instruction
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        $target = [ProcessesFixture.WindowFocus]::GetForegroundWindow() -eq $fixture.MainWindowHandle
        if (& $Probe $target) { return }
        if ($fixture.HasExited) { throw "The fixture exited during $Instruction" }
        Start-Sleep -Milliseconds 100
    } until ($deadline.Elapsed.TotalSeconds -ge 45)
    throw "Timed out: $Instruction"
}

function Read-Selection($Window) {
    $status = Find-ById $Window 'ui::widgets::page::PageMark::Status'
    if (!$status) { $status = $Window }
    $texts = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Text)
    foreach ($text in $status.FindAll([System.Windows.Automation.TreeScope]::Descendants, $texts)) {
        $current = $text.Current
        if (!$current.IsOffscreen -and $current.Name.StartsWith('Selected:')) {
            $current.Name -replace '[\u2066-\u2069]', ''
        }
    }
}

function Test-Above($Window, [string]$First, [string]$Second) {
    $a = Find-ByName $Window $First
    $b = Find-ByName $Window $Second
    $a -and $b -and !$a.Current.IsOffscreen -and !$b.Current.IsOffscreen -and
        $a.Current.BoundingRectangle.Top -lt $b.Current.BoundingRectangle.Top
}

function Get-Requests {
    Read-ActionLog $processActionLog | Where-Object { $_ -like 'rpc*' }
}

function Test-GroupRequests([string]$Verb, [int]$Skip) {
    $actual = @(Get-Requests | Select-Object -Skip $Skip | Sort-Object)
    $expected = @(21, 22, 23 | ForEach-Object { "rpc`t$Verb { pid: $_ }" })
    if ($actual.Count -gt $expected.Count) { throw "Extra RPCs for ${Verb}: $actual" }
    ($actual -join '|') -ceq ($expected -join '|')
}

function Get-ReportChains([int]$AfterLine) {
    $reportById = @{}
    $chains = @{}
    $line = 0
    foreach ($event in (Read-ActionLog $reportTrace)) {
        $line += 1
        $id, $parent, $kind = $event -split "`t"
        if (!$id -or !$parent -or !$kind) { continue }
        if ($kind -eq 'report' -and $line -gt $AfterLine) {
            $reportById[$id] = $id
            $chains[$id] = @{ Services = 0; Renders = 0 }
        } elseif ($reportById.ContainsKey($parent)) {
            $report = $reportById[$parent]
            $reportById[$id] = $report
            $chain = $chains[$report]
            if ($kind -eq 'services') { $chain.Services += 1 }
            if ($kind -eq 'processes-render') { $chain.Renders += 1 }
        }
    }
    $chains.Values
}

$mark = 'ui::pages::processes::marks::ProcessesMark::'
$processActionLog = [IO.Path]::GetTempFileName()
$step = [IO.Path]::GetTempFileName()
$reportTrace = [IO.Path]::GetTempFileName()
$savedEnvironment = @{}
$variables = @{
    UNIPROC_NATIVE_UI_TEST = 'processes-pointer'
    UNIPROC_NATIVE_UI_ROUTE = 'Processes'
    UNIPROC_NATIVE_UI_LOG = $processActionLog
    UNIPROC_PROCESSES_POINTER_STEP = $step
}
if ($Case -eq 'ServiceRefresh') {
    $variables.UNIPROC_PROCESSES_POINTER_TRACE = $reportTrace
    $variables.GUINEA_TRACE_RENDER_MS = '0'
}
try {
    [IO.File]::WriteAllText($step, 'base')
    foreach ($name in $variables.Keys) {
        $savedEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $variables[$name], 'Process')
    }

    Test-Fixture $fixturePath '' {
        param($window)
        $null = Wait-Until 'Notepad and the Chrome group' {
            (Find-ByName $window 'notepad.exe') -and (Find-ByName $window 'chrome.exe')
        }

        switch ($Case) {
            'MultiSelect' {
                Wait-Observation 'Click the Notepad row.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                Wait-Observation 'Ctrl-click the Chrome group row.' {
                    param($target)
                    $target -and ((Read-Selection $window) -contains 'Selected: 4 processes')
                }
                Wait-Observation 'Right-click Notepad, then click Suspend all in the menu.' {
                    param($target)
                    $requests = @(Read-ActionLog $processActionLog | Where-Object { $_ -like 'rpc*' } | Sort-Object)
                    $expected = @(10, 21, 22, 23 | ForEach-Object { "rpc`tSuspend { pid: $_ }" })
                    if ($requests.Count -gt 4) { throw "Unexpected actions: $requests" }
                    $target -and (($requests -join '|') -ceq ($expected -join '|'))
                }
                Wait-Observation 'Ctrl-click Notepad to remove it from the selection.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: chrome\.exe \| Group \(3\)$')
                }
            }
            'Menu' {
                Wait-Observation 'Right-click Notepad.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSuspend")
                }
                Wait-Observation 'Click Suspend.' {
                    param($target)
                    $requests = @(Read-ActionLog $processActionLog | Where-Object { $_ -like 'rpc*' })
                    if ($requests.Count -gt 1) { throw "Unexpected actions: $requests" }
                    $target -and $requests.Count -eq 1 -and $requests[0] -ceq "rpc`tSuspend { pid: 10 }" -and
                        !(Find-ById $window "${mark}MenuSuspend") -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                Wait-Observation 'Open the Notepad chevron and right-click the Untitled - Notepad window row.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSwitchTo") -and
                        !(Find-ById $window "${mark}MenuEndTask") -and
                        !(Find-ById $window "${mark}MenuPin")
                }
                Wait-Observation 'Click Switch to.' {
                    param($target)
                    $target -and (@(Read-ActionLog $processActionLog) -contains "shell`tWindow { handle: 1001, command: SwitchTo }")
                }

                $serviceMenu = 'ui::widgets::service_menu::ServiceMenuMark::'
                Wait-Observation 'Open the svchost.exe chevron and right-click the Windows Audio service row.' {
                    param($target)
                    $target -and (Find-ById $window "${serviceMenu}MenuStop") -and
                        !(Find-ById $window "${mark}MenuEndTask") -and
                        !(Find-ById $window "${mark}MenuPin")
                }
                Wait-Observation 'Click Stop.' {
                    param($target)
                    $requests = @(Read-ActionLog $processActionLog | Where-Object { $_ -like 'rpc*' })
                    if ($requests.Count -gt 2) { throw "Unexpected actions: $requests" }
                    $target -and $requests.Count -eq 2 -and
                        $requests[1] -ceq ('rpc' + "`t" + 'ServiceStop { name: "Audiosrv" }')
                }
            }
            'Focus' {
                Wait-Observation 'Right-click Notepad to select it and open its menu.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSuspend")
                }
                $before = @(Read-ActionLog $processActionLog).Count
                Wait-Observation 'Switch focus to the test terminal or another window.' {
                    param($target)
                    !$target -and (
                        @(Read-ActionLog $processActionLog | Select-Object -Skip $before) -contains "window`tDeactivated"
                    ) -and !(Find-ById $window "${mark}MenuSuspend")
                }
                Wait-Observation 'Restore focus by switching back with Alt+Tab.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
            }
            'Exit' {
                Wait-Observation 'Click Notepad and leave it selected while its fixture process exits.' {
                    param($target)
                    $endTask = Find-ById $window "${mark}EndTask"
                    $target -and $endTask -and $endTask.Current.IsEnabled -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                [IO.File]::WriteAllText($step, 'exit-notepad')
                Wait-Observation 'Observe the exited Notepad with End task disabled.' {
                    param($target)
                    $endTask = Find-ById $window "${mark}EndTask"
                    $target -and $endTask -and !$endTask.Current.IsEnabled -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10 \| Exited$')
                }
                Wait-Observation 'Click cmd.exe to replace the selected exited row.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: cmd\.exe \| PID 40$') -and
                        !(Find-ByName $window 'notepad.exe')
                }
            }
            'Outline' {
                foreach ($child in @('Untitled - Notepad', 'Windows Audio', 'conhost.exe')) {
                    if (Find-ByName $window $child) { throw "$child is visible in a closed row" }
                }
                Wait-Observation 'Click the outside edge of the Notepad chevron slot.' {
                    param($target)
                    $target -and (Test-Above $window 'notepad.exe' 'Untitled - Notepad') -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                Wait-Observation 'Open the service host chevron, then the cmd.exe chevron.' {
                    param($target)
                    $target -and (Test-Above $window 'DHCP Client' 'Windows Audio') -and
                        (Test-Above $window 'cmd.exe' 'conhost.exe')
                }
                Wait-Observation 'Click the status area to clear selection before sorting.' {
                    param($target)
                    $target -and @(Read-Selection $window).Count -eq 0
                }
                Wait-Observation 'Click the Memory header to sort from most to least memory.' {
                    param($target)
                    $target -and (Test-Above $window 'idle.exe' 'cmd.exe')
                }
                Wait-Observation 'Click Memory again to reverse the order.' {
                    param($target)
                    $target -and (Test-Above $window 'cmd.exe' 'idle.exe')
                }
                Wait-Observation 'Click the Background processes (Microsoft) heading to collapse it.' {
                    param($target)
                    $target -and (Find-ByName $window 'Background processes (Microsoft)') -and
                        !(Find-ByName $window 'RuntimeBroker.exe')
                }
                Wait-Observation 'Click the same heading to expand it again.' {
                    param($target)
                    $target -and (Find-ByName $window 'RuntimeBroker.exe') -and
                        @(Read-Selection $window).Count -eq 0
                }
            }
            'Dismissal' {
                Wait-Observation 'Left-click Notepad. It should select without opening a menu.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$') -and
                        !(Find-ById $window "${mark}MenuSuspend")
                }
                Wait-Observation 'Right-click Notepad.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSuspend")
                }
                Wait-Observation 'Click outside the menu over the Chrome row. It must only close the menu.' {
                    param($target)
                    $target -and !(Find-ById $window "${mark}MenuSuspend") -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                Wait-Observation 'Click blank space under the table rows.' {
                    param($target)
                    $end = Find-ById $window "${mark}EndTask"
                    $target -and $end -and !$end.Current.IsEnabled -and @(Read-Selection $window).Count -eq 0
                }
                Wait-Observation 'Click Notepad again.' {
                    param($target)
                    $target -and ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                $before = @(Read-ActionLog $processActionLog).Count
                Wait-Observation 'Click the status area outside the table to clear selection.' {
                    param($target)
                    $target -and @(Read-Selection $window).Count -eq 0 -and
                        (@(Read-ActionLog $processActionLog | Select-Object -Skip $before) -contains "window`tPressedAway")
                }
            }
            'GroupMenu' {
                Wait-Observation 'Right-click the Chrome group.' {
                    param($target)
                    $end = Find-ById $window "${mark}MenuEndGroup"
                    $suspend = Find-ById $window "${mark}MenuSuspendGroup"
                    $target -and $end -and $suspend -and (Find-ById $window "${mark}MenuSearchOnline") -and
                        !(Find-ById $window "${mark}MenuEndTask") -and !(Find-ById $window "${mark}MenuSuspend") -and
                        !(Find-ById $window "${mark}MenuResumeGroup") -and !(Find-ById $window "${mark}MenuResume")
                }
                Wait-Observation 'Click Suspend all. All three fixture Chrome PIDs must be requested.' {
                    param($target)
                    $target -and (Test-GroupRequests 'Suspend' 0) -and !(Find-ById $window "${mark}MenuEndGroup")
                }
                Wait-Observation 'Right-click the Chrome group again, then click End all 3 and wait for selection to clear.' {
                    param($target)
                    $target -and (Test-GroupRequests 'Kill' 3) -and !(Find-ById $window "${mark}MenuEndGroup") -and
                        @(Read-Selection $window).Count -eq 0
                }
                Wait-Observation 'Select Chrome again. Look for End tree tasks in the header.' {
                    param($target)
                    $end = Find-ById $window "${mark}EndTask"
                    $target -and $end -and $end.Current.IsEnabled -and (Find-ByName $window 'End tree tasks')
                }
                Wait-Observation 'Click End tree tasks. The same Chrome processes should be requested.' {
                    param($target)
                    $target -and (Test-GroupRequests 'Kill' 6)
                }
            }
            'Priority' {
                [IO.File]::WriteAllText($step, 'notepad-suspended')
                Wait-Observation 'Right-click Notepad. The menu should offer Resume.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuResume") -and !(Find-ById $window "${mark}MenuSuspend")
                }
                Wait-Observation 'Select Set priority.' {
                    param($target)
                    if (!$target -or (Find-ById $window "${mark}MenuEndTask")) { return $false }
                    foreach ($level in @('Realtime', 'High', 'AboveNormal', 'Normal', 'BelowNormal', 'Low')) {
                        if (!(Find-ById $window "${mark}MenuPriority$level")) { return $false }
                    }
                    return $true
                }
                Wait-Observation 'Select High. The menu should close and the RPC should name PID 10.' {
                    param($target)
                    $requests = @(Get-Requests)
                    $target -and $requests.Count -eq 1 -and
                        $requests[0] -ceq "rpc`tSetPriority { pid: 10, priority: High }" -and
                        !(Find-ById $window "${mark}MenuPriorityHigh")
                }
                Wait-Observation 'Right-click cmd.exe. Its menu should offer Suspend.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSuspend") -and !(Find-ById $window "${mark}MenuResume")
                }
            }
            'Wheel' {
                [IO.File]::WriteAllText($step, 'long-list')
                $scroll = Wait-Until 'a scrollable Processes table' {
                    $table = Find-ById $window 'ui::widgets::table::view::TableMark::Scroll'
                    if ($table) {
                        $pattern = $table.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
                        if ($pattern.Current.VerticallyScrollable) { $pattern }
                    }
                }
                $top = $scroll.Current.VerticalScrollPercent
                Wait-Observation 'Right-click Notepad.' {
                    param($target)
                    $target -and (Find-ById $window "${mark}MenuSuspend")
                }
                Write-Host 'For the next six seconds, wheel down over the table outside the popup. Keep the menu open.'
                $sampling = [Diagnostics.Stopwatch]::StartNew()
                do {
                    if ([ProcessesFixture.WindowFocus]::GetForegroundWindow() -ne $fixture.MainWindowHandle -or
                        !(Find-ById $window "${mark}MenuSuspend")) { throw 'Focus or the menu was lost during the wheel check' }
                    if ($scroll.Current.VerticalScrollPercent -ne $top) { throw 'The menu leaked wheel input to the table' }
                    Start-Sleep -Milliseconds 100
                } until ($sampling.Elapsed.TotalSeconds -ge 6)
                Wait-Observation 'Dismiss the menu and wheel down at the same point.' {
                    param($target)
                    $target -and !(Find-ById $window "${mark}MenuSuspend") -and
                        $scroll.Current.VerticalScrollPercent -gt $top
                }
            }
            'ServiceRefresh' {
                $serviceMenu = 'ui::widgets::service_menu::ServiceMenuMark::'
                Wait-Observation 'Open the service-host chevron and right-click Windows Audio.' {
                    param($target)
                    $start = Find-ById $window "${serviceMenu}MenuStart"
                    $stop = Find-ById $window "${serviceMenu}MenuStop"
                    $target -and $start -and $stop -and !$start.Current.IsEnabled -and $stop.Current.IsEnabled
                }
                [IO.File]::WriteAllText($step, 'service-stopped')
                Wait-Observation 'Leave the same menu open while Windows Audio stops.' {
                    param($target)
                    $start = Find-ById $window "${serviceMenu}MenuStart"
                    $stop = Find-ById $window "${serviceMenu}MenuStop"
                    $target -and $start -and $stop -and $start.Current.IsEnabled -and !$stop.Current.IsEnabled
                }
                Wait-Observation 'Click outside the popup to dismiss the service menu.' {
                    param($target)
                    $target -and !(Find-ById $window "${serviceMenu}MenuStop")
                }
                $before = @(Read-ActionLog $reportTrace).Count
                [IO.File]::WriteAllText($step, 'base')
                $null = Wait-Until 'settled Windows reports with the service menu closed' {
                    $reports = @(Get-ReportChains $before)
                    $reports.Count -ge 3 -and ($reports | Where-Object { $_.Services -gt 0 })
                }
                $extra = @(Get-ReportChains $before | Where-Object { $_.Services -gt 0 -and $_.Renders -gt 1 })
                if ($extra.Count) { throw 'A report redrew Processes twice with the service menu closed' }
            }
            'EndTask' {
                Wait-Observation 'Click Notepad and check that the header offers End task.' {
                    param($target)
                    $end = Find-ById $window "${mark}EndTask"
                    $target -and $end -and $end.Current.IsEnabled -and
                        ((Read-Selection $window) -match '^Selected: notepad\.exe \| PID 10$')
                }
                Wait-Observation 'Click End task in the header.' {
                    param($target)
                    $requests = @(Get-Requests)
                    if ($requests.Count -gt 1) { throw "Unexpected actions: $requests" }
                    $target -and $requests.Count -eq 1 -and $requests[0] -ceq "rpc`tKill { pid: 10 }"
                }
                Wait-Observation 'Wait for End task to release the selection.' {
                    param($target)
                    $end = Find-ById $window "${mark}EndTask"
                    $target -and $end -and !$end.Current.IsEnabled -and @(Read-Selection $window).Count -eq 0
                }
            }
        }
    }
    Write-Output "PASS Processes pointer case $Case"
} finally {
    foreach ($name in $savedEnvironment.Keys) {
        [Environment]::SetEnvironmentVariable($name, $savedEnvironment[$name], 'Process')
    }
    Remove-Item -LiteralPath $processActionLog, $step, $reportTrace
}
