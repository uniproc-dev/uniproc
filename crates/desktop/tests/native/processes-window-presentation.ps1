param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$scrollId = 'ui::widgets::table::view::TableMark::Scroll'
$windowPattern = [System.Windows.Automation.WindowPattern]::Pattern

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)
        $null = Wait-Until 'the initial Processes table and its initial CPU reading' {
            (Find-ByName $window 'memory-example-0.exe') -and (Find-ByName $window '25.0%')
        }
        $table = Wait-Until 'the Processes scroll viewer' { Find-ById $window $scrollId }
        $tableId = $table.GetRuntimeId() -join ','
        $null = Wait-Until 'an initial Processes render trace' {
            @(Read-ActionLog $traceLog) -match '^render\t(?:.*::)?Processes$'
        }

        $before = @(Read-ActionLog $traceLog).Count
        $pattern = $window.GetCurrentPattern($windowPattern)
        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
        $null = Wait-Until 'a minimized window and its presentation event' {
            $events = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
            $pattern.Current.WindowVisualState -eq 'Minimized' -and
                ($events -match '^publish\t.*WindowPresentationChanged$')
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'navigation')
        $null = Wait-Until 'the Processes actor receiving reports while minimized' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before |
                Where-Object { $_ -match '^push\t.*ProcessesState$' }).Count -ge 2
        }
        if ($pattern.Current.WindowVisualState -ne 'Minimized') { throw 'The fixture restored before receiving reports' }
        if (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^render\t(?:.*::)?Processes$') {
            throw 'A report redrew Processes while it remained minimized'
        }

        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
        $table = Wait-Until 'the restored Processes table with the latest CPU reading' {
            if ($pattern.Current.WindowVisualState -eq 'Normal' -and
                (Find-ByName $window 'memory-example-0.exe') -and (Find-ByName $window '66.0%')) {
                Find-ById $window $scrollId
            }
        }
        if (($table.GetRuntimeId() -join ',') -ne $tableId) {
            throw 'Restoring the window replaced the native Processes scroll viewer'
        }
        Write-Output 'PASS Processes receives reports without rendering while minimized and reuses its table on restore'
    }
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
