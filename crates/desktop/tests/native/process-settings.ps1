param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'search'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'

$openSettings = 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
$back = 'ui::pages::processes::marks::ProcessesSettingsMark::Back'
$statusGroup = 'ui::pages::processes::marks::ProcessesSettingsMark::StatusIconsGroup'
$statusIcon = 'app_contracts::features::processes::model::StatusIcon'
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$toggle = [System.Windows.Automation.TogglePattern]::Pattern

function Open-StatusGroup($Window) {
    $group = Wait-Until 'the status icons expander' { Find-ById $Window $statusGroup }
    $pattern = $group.GetCurrentPattern($expand)
    if ($pattern.Current.ExpandCollapseState -eq 'Collapsed') { $pattern.Expand() }
}

function Get-StatusSwitch($Window, [string]$Icon) {
    $element = Wait-Until "the $Icon status icon switch" { Find-ById $Window "${statusIcon}::$Icon" }
    $element.GetCurrentPattern($toggle)
}

function Assert-StatusChoices($Window) {
    $null = Wait-Until 'Efficiency off, Elevated on, and Hung still on' {
        ((Get-StatusSwitch $Window 'Efficiency').Current.ToggleState -eq 'Off') -and
            ((Get-StatusSwitch $Window 'Elevated').Current.ToggleState -eq 'On') -and
            ((Get-StatusSwitch $Window 'Hung').Current.ToggleState -eq 'On')
    }
}

Test-Fixture $Executable $PidFile {
    param($window)

    Invoke-Element (Wait-Until 'the Processes settings button' { Find-ById $window $openSettings })
    Open-StatusGroup $window
    $efficiency = Get-StatusSwitch $window 'Efficiency'
    if ($efficiency.Current.ToggleState -ne 'On') { throw 'Efficiency is off by default' }
    $efficiency.Toggle()
    $null = Wait-Until 'Efficiency off' { (Get-StatusSwitch $window 'Efficiency').Current.ToggleState -eq 'Off' }
    (Get-StatusSwitch $window 'Elevated').Toggle()
    Assert-StatusChoices $window

    Invoke-Element (Wait-Until 'the Processes settings breadcrumb' { Find-ById $window $back })
    Invoke-Element (Wait-Until 'the Processes settings button again' { Find-ById $window $openSettings })
    Open-StatusGroup $window
    Assert-StatusChoices $window

    Write-Output 'PASS Status icon choices update independently and survive reopening Processes settings'
}
