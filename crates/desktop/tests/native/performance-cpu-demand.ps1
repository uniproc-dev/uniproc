param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile -or !$env:GUINEA_UIA_HELPERS) { throw 'Use the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')

$report = [IO.Path]::GetTempFileName()
$control = [IO.Path]::GetTempFileName()
$demandLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Performance'
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $report
$env:UNIPROC_NATIVE_PERFORMANCE_CONTROL_FILE = $control
$env:UNIPROC_NATIVE_UI_LOG = $demandLog
$prefix = 'ui::pages::performance::marks::PerformanceMark::'

function Select-Section($Window, [string]$Section) {
    $item = Wait-Until "the $Section tab" { Find-ById $Window "$prefix${Section}Tab" }
    $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
}

function Invoke-Resource($Window, [string]$Resource) {
    Invoke-Element (Wait-Until "the $Resource resource" { Find-ById $Window "$prefix${Resource}Resource" })
}

function Expect-Demand([string]$ExpectedDemand, [string]$Reason, [scriptblock]$Change) {
    $before = @(Read-ActionLog $demandLog).Count
    & $Change
    $null = Wait-Until "CPU demand $ExpectedDemand after $Reason" {
        $events = @(Read-ActionLog $demandLog | Select-Object -Skip $before | Where-Object { $_ -like "demand`t*" })
        $events.Count -gt 0 -and $events[-1] -ceq "demand`t$ExpectedDemand"
    }
}

function Wait-View($Window, [string]$Present, [string]$Absent) {
    $null = Wait-Until "$Present and no $Absent" {
        (Find-ByName $Window $Present) -and !(Find-ByName $Window $Absent)
    }
}

try {
    [IO.File]::WriteAllText($report, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)
        $pattern = $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern)
        Wait-View $window 'Utilization' 'Peak'
        $initial = @(Read-ActionLog $demandLog | Where-Object { $_ -like "demand`t*" })
        if ($initial.Count -ne 1 -or $initial[0] -cne "demand`tfalse") {
            throw "Expected demand off in CPU Overview, got [$initial]"
        }

        Expect-Demand 'true' 'switching to Processes' { Select-Section $window 'Processes' }
        Wait-View $window 'Peak' 'Utilization'
        $null = Wait-Until 'a live participant row' { Find-ByName $window 'memory-example-0.exe' }
        [IO.File]::WriteAllText($control, 'away')
        $null = Wait-Until 'the PressedAway event' { (Read-ActionLog $demandLog) -ccontains "step`taway" }
        [IO.File]::WriteAllText($report, 'navigation')
        $cpu = Wait-Until 'the CPU resource' { Find-ById $window "${prefix}CpuResource" }
        $null = Wait-Until 'a fresh CPU report after PressedAway' { Find-ByName $cpu '66.0%' }
        Wait-View $window 'Peak' 'Utilization'
        $null = Wait-Until 'the participant row after PressedAway' { Find-ByName $window 'memory-example-0.exe' }

        Expect-Demand 'false' 'minimizing' {
            $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
            $null = Wait-Until 'the native window to minimize' { $pattern.Current.WindowVisualState -eq 'Minimized' }
        }
        if ($pattern.Current.WindowVisualState -ne 'Minimized') { throw 'The fixture did not minimize' }
        Expect-Demand 'true' 'restoring' {
            $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
        }
        Wait-View $window 'Peak' 'Utilization'

        Expect-Demand 'false' 'switching to Memory' { Invoke-Resource $window 'Memory' }
        Wait-View $window 'In use' 'Peak'
        Expect-Demand 'true' 'returning to CPU' { Invoke-Resource $window 'Cpu' }
        Wait-View $window 'Peak' 'Utilization'
        Expect-Demand 'false' 'switching to Details' { Select-Section $window 'Details' }
        Wait-View $window 'Temperature' 'Peak'

        $demand = @(Read-ActionLog $demandLog | Where-Object { $_ -like "demand`t*" })
        $expected = @('false', 'true', 'false', 'true', 'false', 'true', 'false') | ForEach-Object { "demand`t$_" }
        if (($demand -join '|') -cne ($expected -join '|')) {
            throw "Unexpected CPU demand sequence [$demand]"
        }
    }
    Write-Output 'PASS CPU demand follows section, resource and native window presentation'
} catch {
    Get-Content -LiteralPath $demandLog
    throw
} finally {
    Remove-Item -LiteralPath $report, $control, $demandLog
}
