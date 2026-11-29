param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Performance'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$windowPattern = [System.Windows.Automation.WindowPattern]::Pattern
$memory = 'ui::pages::performance::marks::PerformanceMark::MemoryResource'

try {
    [IO.File]::WriteAllText($step, 'base')

    Test-Fixture $Executable $PidFile {
        param($window)
        $null = Wait-Until 'the running Performance view' { Find-ByName $window 'Fixture processor model' }
        Invoke-Element (Wait-Until 'the Memory resource' { Find-ById $window $memory })
        $null = Wait-Until 'the Memory statistics' { Find-ByName $window 'In use' }
        $null = Wait-Until 'visible sidebar and Performance render traces' {
            $events = @(Read-ActionLog $traceLog)
            ($events -match '^render\t.*Performance$') -and ($events -match '^render\t.*SidebarCharts$')
        }

        $before = @(Read-ActionLog $traceLog).Count
        $pattern = $window.GetCurrentPattern($windowPattern)
        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
        $null = Wait-Until 'the minimized Performance window and its presentation event' {
            $events = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
            $pattern.Current.WindowVisualState -eq 'Minimized' -and ($events -match '^publish\t.*WindowPresentationChanged$')
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'navigation')
        $null = Wait-Until 'two metrics samples while the window remains minimized' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before | Where-Object { $_ -match '^push\t.*MetricsState$' }).Count -ge 2
        }
        if ($pattern.Current.WindowVisualState -ne 'Minimized') { throw 'The fixture restored before receiving samples' }
        $whileMinimized = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
        if ($whileMinimized -match '^render\t.*(Performance|SidebarCharts)$') {
            throw 'A metrics update redrew Performance or SidebarCharts while minimized'
        }

        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
        $null = Wait-Until 'the same Memory view and the latest CPU sample after restoring' {
            $pattern.Current.WindowVisualState -eq 'Normal' -and
                (Find-ByName $window 'In use') -and (Find-ByName $window '66.0%')
        }
    }

    Write-Output 'PASS metrics continue without redrawing Performance and SidebarCharts while minimized'
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
