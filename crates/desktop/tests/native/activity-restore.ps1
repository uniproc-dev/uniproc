param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'activity-helpers.ps1')
. (Join-Path $PSScriptRoot 'action-log.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Activity'
$env:UNIPROC_ACTIVITY_EXITS_ONLY = '0'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_ACTIVITY_UPDATE_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$windowPattern = [System.Windows.Automation.WindowPattern]::Pattern
$minimized = [System.Windows.Automation.WindowVisualState]::Minimized
$normal = [System.Windows.Automation.WindowVisualState]::Normal

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'baseline Activity rows and render trace' {
            (Find-ActivityText $window 'taskhostw.exe') -and
                (@(Read-ActionLog $traceLog) -match '^render\t.*Activity$')
        }

        $before = @(Read-ActionLog $traceLog).Count
        $pattern = $window.GetCurrentPattern($windowPattern)
        $pattern.SetWindowVisualState($minimized)
        $null = Wait-Until 'the minimized Activity window and presentation event' {
            $pattern.Current.WindowVisualState -eq $minimized -and
                (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^publish\t.*WindowPresentationChanged$')
        }

        # The presentation transition itself can render the retained declaration.
        Start-Sleep -Milliseconds 350
        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'append')
        $null = Wait-Until 'the new process batch arriving while minimized' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^publish\t.*WindowsProcessEvents$'
        }
        # Cover multiple 250 ms Activity flush opportunities before restoring.
        Start-Sleep -Seconds 1
        if ($pattern.Current.WindowVisualState -ne $minimized) { throw 'The window restored before the assertion' }
        $hidden = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
        if ($hidden -match '^push\t.*ActivityState$') { throw 'Activity projected new state while minimized' }
        if ($hidden -match '^render\t.*Activity$') { throw 'Activity redrew while minimized' }

        $pattern.SetWindowVisualState($normal)
        $null = Wait-Until 'the retained and new Activity rows after restoring' {
            $pattern.Current.WindowVisualState -eq $normal -and
                (Find-ActivityText $window 'taskhostw.exe') -and
                (Find-ActivityText $window 'fixture-newer.exe') -and
                (Find-ActivityText $window 'fixture-latest.exe')
        }
        Write-Output 'PASS Activity received events while minimized and showed both after restoring'
    }
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
