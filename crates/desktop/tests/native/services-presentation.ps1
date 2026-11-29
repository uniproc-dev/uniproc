param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Services presentation through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')

$env:UNIPROC_NATIVE_UI_TEST = 'services-presentation'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_SERVICES_STEP_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$windowPattern = [System.Windows.Automation.WindowPattern]::Pattern
$scrollPattern = [System.Windows.Automation.ScrollPattern]::Pattern
$scrollId = 'ui::widgets::table::view::TableMark::Scroll'
$beforeLabel = 'Fixture service before minimize'
$afterLabel = 'Fixture service updated while minimized'
$servicesRender = '^render\t(?:.*::)?Services$'

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'the visible Services report' { Find-ByName $window $beforeLabel }
        $viewer = Wait-Until 'the native Services scroll viewer' { Find-ById $window $scrollId }
        $null = $viewer.GetCurrentPattern($scrollPattern)
        $identity = $viewer.GetRuntimeId() -join ','
        $null = Wait-Until 'a visible Services render trace' {
            (Read-ActionLog $traceLog) -match $servicesRender
        }

        $before = @(Read-ActionLog $traceLog).Count
        $pattern = $window.GetCurrentPattern($windowPattern)
        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
        $null = Wait-Until 'the minimized window and its presentation event' {
            $events = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
            $pattern.Current.WindowVisualState -eq 'Minimized' -and
                ($events -match '^publish\t.*WindowPresentationChanged$')
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'update')
        $null = Wait-Until 'the ServicesState update and the next report while minimized' {
            $pushed = $false
            foreach ($event in (Read-ActionLog $traceLog | Select-Object -Skip $before)) {
                if ($event -match '^push\t.*ServicesState$') { $pushed = $true }
                if ($pushed -and $event -match '^publish\t.*WindowsReportMessage$') { return $true }
            }
        }
        if ($pattern.Current.WindowVisualState -ne 'Minimized') {
            throw 'The window restored before the Services report arrived'
        }
        if ((Read-ActionLog $traceLog | Select-Object -Skip $before) -match $servicesRender) {
            throw 'The report redrew Services while minimized'
        }

        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
        $null = Wait-Until 'the updated service in the restored window' {
            $pattern.Current.WindowVisualState -eq 'Normal' -and (Find-ByName $window $afterLabel)
        }
        if (Find-ByName $window $beforeLabel) { throw 'The old service name is still visible' }
        $restored = Wait-Until 'the restored Services scroll viewer' { Find-ById $window $scrollId }
        if (($restored.GetRuntimeId() -join ',') -cne $identity) {
            throw 'Restoring the window replaced the Services scroll viewer'
        }
    }
    Write-Output 'PASS Services accepts reports while minimized and restores the same table with the latest data'
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
