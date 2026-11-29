param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'routing'

$links = [ordered]@{
    ProcessesSettings = 'ui::pages::processes::marks::ProcessesSettingsMark::Back'
    ActivityGroups = 'ui::pages::activity::marks::ActivityGroupsMark::Back'
    SystemTools = 'ui::pages::system::marks::SystemMark::Back'
    ServicesSettings = 'ui::pages::services::marks::ServicesSettingsMark::Back'
    CompactSettings = 'ui::pages::settings::compact::CompactSettingsMark::Back'
}

foreach ($page in $links.Keys) {
    $env:UNIPROC_NATIVE_UI_ROUTE = $page
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until "the $page initial page" { Find-ById $window $links[$page] }
        foreach ($other in $links.Keys) {
            if ($other -ne $page -and (Find-ById $window $links[$other])) {
                throw "$other opened alongside the $page deep link"
            }
        }
    }
}

Write-Output 'PASS all five nested routes mount as initial window routes'
