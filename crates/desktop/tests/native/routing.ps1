param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'routing'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'

$services = 'ui::pages::services::marks::ServicesMark::OpenSettings'
$settings = 'ui::pages::settings::marks::SettingsMark::Compact'

$nestedRoutes = @(
    @{ Nav = 'Processes'; Open = 'ui::pages::processes::marks::ProcessesMark::OpenSettings';
       Back = 'ui::pages::processes::marks::ProcessesSettingsMark::Back' }
    @{ Nav = 'Activity'; Open = 'ui::pages::activity::marks::ActivityMark::ManageGroups';
       Back = 'ui::pages::activity::marks::ActivityGroupsMark::Back' }
    @{ Nav = 'System'; Open = 'ui::pages::system::marks::SystemMark::Tools';
       Back = 'ui::pages::system::marks::SystemMark::Back' }
)

Test-Fixture $Executable $PidFile {
    param($window)

    $null = Wait-Until 'the Services landing page' { Find-ById $window $services }
    Select-Navigation $window 'Settings'
    $null = Wait-Until 'the Settings landing page' { Find-ById $window $settings }

    foreach ($route in $nestedRoutes) {
        Select-Navigation $window $route.Nav
        if ($route.Nav -eq 'Activity') {
            Invoke-Element (Wait-Until 'the Activity menu' {
                Find-ById $window 'ui::pages::activity::marks::ActivityMark::Menu'
            })
        }
        Invoke-Element (Wait-Until "the $($route.Nav) landing page" {
            Find-ById $window $route.Open
        })
        $null = Wait-Until "the nested $($route.Nav) page" { Find-ById $window $route.Back }

        Select-Navigation $window 'Services'
        $null = Wait-Until 'Services after leaving the nested page' { Find-ById $window $services }
        Select-Navigation $window $route.Nav
        $null = Wait-Until "the remembered $($route.Nav) page" { Find-ById $window $route.Back }
        if (Find-ById $window $route.Open) { throw "$($route.Nav) returned to its landing page" }
    }

    Write-Output 'PASS native sidebar opens landing pages and restores nested routes'
}
