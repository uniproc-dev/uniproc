param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Shell routing through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
. (Join-Path $PSScriptRoot 'navigation.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'shell'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'
$env:GUINEA_TRACE_RENDER_MS = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$saved = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_SHELL_STEP = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$env:UNIPROC_NATIVE_SHELL_SAVED_ROUTE = $saved
$services = 'ui::pages::services::marks::ServicesMark::OpenSettings'
$settings = 'ui::pages::settings::marks::SettingsMark::Compact'
$activity = 'ui::pages::activity::marks::ActivityMark::Menu'

function Read-SavedRoute {
    Get-Content -LiteralPath $saved -Raw -ErrorAction SilentlyContinue
}

function Wait-ReportsAfter([int]$Before) {
    $null = Wait-Until 'a new report on the application bus' {
        @(Read-ActionLog $traceLog | Select-Object -Skip $Before) -match '^publish\t.*WindowsReportMessage$'
    }
}

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'initial Services and its remembered route' {
            (Find-ById $window $services) -and (Read-SavedRoute) -ceq 'Services'
        }
        Start-Sleep -Milliseconds 350

        $before = @(Read-ActionLog $traceLog).Count
        Select-Navigation $window 'Processes'
        $null = Wait-Until 'Processes remembered by Shell' { (Read-SavedRoute) -ceq 'Processes' }
        [IO.File]::WriteAllText($step, 'initial')
        $null = Wait-Until 'the original process table' { Find-ByName $window 'shell-before.exe' }

        Select-Navigation $window 'Performance'
        $null = Wait-Until 'Performance remembered by Shell' { (Read-SavedRoute) -ceq 'Performance' }
        Select-Navigation $window 'Settings'
        $null = Wait-Until 'Settings without overwriting Performance' {
            (Find-ById $window $settings) -and (Read-SavedRoute) -ceq 'Performance'
        }
        Invoke-Element (Find-ById $window $settings)
        $null = Wait-Until 'Compact settings without overwriting Performance' {
            (Find-ById $window 'ui::pages::settings::compact::CompactSettingsMark::Back') -and
                (Read-SavedRoute) -ceq 'Performance'
        }
        Select-Navigation $window 'Services'
        $null = Wait-Until 'Services remembered again' { (Read-SavedRoute) -ceq 'Services' }
        $drawn = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
        if (!($drawn -match '^render\t.*\bShell$') -or ($drawn -match '^render\t.*\bMainWindow$')) {
            throw 'Navigation should render Shell while keeping MainWindow unchanged'
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'processes-update')
        Wait-ReportsAfter $before
        Select-Navigation $window 'Processes'
        $null = Wait-Until 'the original table retained on return' { Find-ByName $window 'shell-before.exe' }
        if (Find-ByName $window 'shell-after.exe') { throw 'The sleeping Processes area applied a report' }
        [IO.File]::WriteAllText($step, 'processes-update-visible')
        $null = Wait-Until 'the table catches up after waking' { Find-ByName $window 'shell-after.exe' }

        Select-Navigation $window 'Services'
        $null = Wait-Until 'Services before a queued redraw' { Find-ByName $window 'Shell fixture service' }
        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'services-pending')
        Wait-ReportsAfter $before
        $null = Wait-Until 'Settings presented and Services put to sleep' {
            $settingsShown = (Find-ById $window $settings) -or
                (Find-ById $window 'ui::pages::settings::compact::CompactSettingsMark::Back')
            $settingsShown -and !(Find-ById $window $services) -and
                (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -contains "scope`tServicesAsleep")
        }
        $departure = @(Read-ActionLog $traceLog | Select-Object -Skip $before)
        $asleep = [Array]::IndexOf($departure, "scope`tServicesAsleep")
        $whileVisible = @($departure | Select-Object -First $asleep)
        if (!($whileVisible -match '^push\t.*ServicesState$')) {
            throw 'The report did not queue a Services state change before departure'
        }
        if ($departure | Select-Object -Skip ($asleep + 1) | Where-Object { $_ -match '^render\t.*\bServices$' }) {
            throw "Services rendered after the scope went to sleep:`n$($departure -join "`n")"
        }
        Write-Output ('Services departure order: ' + (($departure | Where-Object {
            $_ -match 'Services(State|Asleep)?$|WindowsReportMessage$|\bSettings$'
        }) -join ' -> '))

        $beforeHiddenReport = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'services-hidden')
        Wait-ReportsAfter $beforeHiddenReport
        $null = Wait-Until 'the sleeping Services area observed after the report' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $beforeHiddenReport) -match '^scope\tServicesState(Retained|Changed)$'
        }
        Start-Sleep -Milliseconds 350
        $hidden = @(Read-ActionLog $traceLog | Select-Object -Skip $beforeHiddenReport)
        if (($hidden -contains "scope`tServicesStateChanged") -or
            ($hidden -match '^render\t.*\bServices$')) {
            throw "A report sent while Services was asleep affected the route:`n$($hidden -join "`n")"
        }

        Select-Navigation $window 'Activity'
        $null = Wait-Until 'Activity before leaving on PressedAway' { Find-ById $window $activity }
        [IO.File]::WriteAllText($step, 'leave-activity')
        $null = Wait-Until 'Services after PressedAway and navigation in one turn' {
            (Find-ById $window $services) -and !(Find-ById $window $activity)
        }
    }
    Write-Output 'PASS Shell route persistence, Processes sleep and navigation with queued updates'
} finally {
    Remove-Item -LiteralPath $step, $traceLog, $saved
}
