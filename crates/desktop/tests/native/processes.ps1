param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'search'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'

$openSettings = 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
$back = 'ui::pages::processes::marks::ProcessesSettingsMark::Back'

Test-Fixture $Executable $PidFile {
    param($window)

    $null = Wait-Until 'both fixture processes on the overview' {
        (Find-ByName $window 'SearchWorker.exe') -and (Find-ByName $window 'AnotherProcess.exe')
    }
    Invoke-Element (Wait-Until 'the Processes settings button' { Find-ById $window $openSettings })
    $breadcrumb = Wait-Until 'the Processes settings breadcrumb' {
        $element = Find-ById $window $back
        if ($element -and !$element.Current.IsOffscreen) { $element }
    }
    Invoke-Element $breadcrumb
    $null = Wait-Until 'the Processes overview after clicking the breadcrumb' {
        $button = Find-ById $window $openSettings
        $button -and !$button.Current.IsOffscreen -and
            (Find-ByName $window 'SearchWorker.exe') -and (Find-ByName $window 'AnotherProcess.exe')
    }

    Write-Output 'PASS Processes settings opens from the overview and its breadcrumb returns to the process list'
}
