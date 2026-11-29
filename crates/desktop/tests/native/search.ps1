param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')
. (Join-Path $PSScriptRoot 'search-field.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'search'

$searchField = 'ui::widgets::list_search::ListSearchMark::SearchField'
$noMatches = 'ui::widgets::list_search::ListSearchMark::NoMatches'
$settings = 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
$back = 'ui::pages::processes::marks::ProcessesSettingsMark::Back'

function Set-Query($Window, [string]$Query) {
    (Get-SearchEntry $Window).SetValue($Query)
}

Test-Fixture $Executable $PidFile {
    param($window)

    $null = Wait-Until 'both unfiltered processes' {
        (Find-ByName $window 'SearchWorker.exe') -and (Find-ByName $window 'AnotherProcess.exe')
    }
    Set-Query $window ' 42 '
    $null = Wait-Until 'only PID 42' {
        (Find-ByName $window 'SearchWorker.exe') -and !(Find-ByName $window 'AnotherProcess.exe')
    }

    Select-Navigation $window 'Services'
    $null = Wait-Until 'the unfiltered service' { Find-ByName $window 'Fixture Service' }
    Set-Query $window 'no-such-service'
    $null = Wait-Until 'no matching services' { Find-ById $window $noMatches }
    Set-Query $window 'SERVICE_ID'
    $null = Wait-Until 'the service matched by its internal name' {
        (Find-ByName $window 'Fixture Service') -and !(Find-ById $window $noMatches)
    }

    Select-Navigation $window 'Processes'
    Invoke-Element (Wait-Until 'process settings' { Find-ById $window $settings })
    $return = Wait-Until 'the settings breadcrumb' { Find-ById $window $back }
    if (Find-ById $window $searchField) { throw 'Process settings show a search field' }
    Invoke-Element $return

    $null = Wait-Until 'the restored process query' {
        (Find-ByName $window 'SearchWorker.exe') -and !(Find-ByName $window 'AnotherProcess.exe')
    }
    Set-Query $window 'no-such-process'
    $null = Wait-Until 'no matching processes' { Find-ById $window $noMatches }
    Set-Query $window ''
    $null = Wait-Until 'the restored unfiltered processes' {
        (Find-ByName $window 'AnotherProcess.exe') -and !(Find-ById $window $noMatches)
    }

    Write-Output 'PASS Processes and Services searches filter independently across native navigation'
}
