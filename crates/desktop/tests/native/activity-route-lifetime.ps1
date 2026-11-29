param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Activity routing through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
. (Join-Path $PSScriptRoot 'activity-helpers.ps1')
. (Join-Path $PSScriptRoot 'navigation.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Activity'
$env:UNIPROC_ACTIVITY_EXITS_ONLY = '0'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_ACTIVITY_UPDATE_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$settings = 'ui::pages::settings::marks::SettingsMark::Compact'

try {
    Test-Fixture $Executable $PidFile {
        param($window)
        $null = Wait-Until 'the original Activity rows' { Find-ActivityText $window 'taskhostw.exe' }
        Select-Navigation $window 'Settings'
        $null = Wait-Until 'Settings after leaving Activity' {
            (Find-ById $window $settings) -and !(Find-ById $window ($activity + 'Menu'))
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'append')
        $null = Wait-Until 'process events arriving outside Activity' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^publish\t.*WindowsProcessEvents$'
        }
        Start-Sleep -Seconds 1
        $asleep = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
        if ($asleep -match '^(push\t.*ActivityState|render\t.*\bActivity)$') {
            throw 'Activity projected or rendered while its route was asleep'
        }

        Select-Navigation $window 'Activity'
        $null = Wait-Until 'the original and buffered rows on returning to Activity' {
            (Find-ActivityText $window 'taskhostw.exe') -and
                (Find-ActivityText $window 'fixture-newer.exe') -and
                (Find-ActivityText $window 'fixture-latest.exe')
        }
    }
    Write-Output 'PASS Activity catches up on return after pausing its projection'
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
