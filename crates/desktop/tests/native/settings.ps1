param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'settings'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Settings'

$prefix = 'ui::pages::settings::marks::SettingsMark::'
$rangePattern = [System.Windows.Automation.RangeValuePattern]::Pattern
$selectionPattern = [System.Windows.Automation.SelectionPattern]::Pattern
$selectionItemPattern = [System.Windows.Automation.SelectionItemPattern]::Pattern
$expandPattern = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$togglePattern = [System.Windows.Automation.TogglePattern]::Pattern

function Get-Control($Window, [string]$Name) {
    Wait-Until "the $Name setting" { Find-ById $Window "$prefix$Name" }
}

function Read-Choice($Window, [string]$Name) {
    $selection = (Get-Control $Window $Name).GetCurrentPattern($selectionPattern)
    $selection.Current.GetSelection() | ForEach-Object { $_.Current.Name }
}

function Select-Choice($Window, [string]$Name, [string]$Choice) {
    $control = Get-Control $Window $Name
    $control.GetCurrentPattern($expandPattern).Expand()
    $item = Wait-Until "the $Choice option in $Name" {
        $control.FindFirst(
            [System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.PropertyCondition]::new(
                [System.Windows.Automation.AutomationElement]::NameProperty, $Choice))
    }
    $item.GetCurrentPattern($selectionItemPattern).Select()
    $collapse = (Get-Control $Window $Name).GetCurrentPattern($expandPattern)
    if ($collapse.Current.ExpandCollapseState -eq 'Expanded') { $collapse.Collapse() }
}

function Read-Toggle($Window, [string]$Name) {
    (Get-Control $Window $Name).GetCurrentPattern($togglePattern).Current.ToggleState
}

function Assert-Toggle($Window, [string]$Name, [string]$Expected) {
    $null = Wait-Until "$Name is $Expected" { (Read-Toggle $Window $Name) -eq $Expected }
}

function Read-Number($Window) {
    $field = Find-ById $Window "${prefix}UpdateSpeedValue"
    if (!$field) { return }

    [object]$range = $null
    if ($field.TryGetCurrentPattern($rangePattern, [ref]$range)) {
        return $range.Current.Value
    }

    $edit = $field.FindFirst(
        [System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
            [System.Windows.Automation.ControlType]::Edit))
    if ($edit) {
        $value = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        return [double]$value.Current.Value
    }
}

Test-Fixture $Executable $PidFile {
    param($window)

    $slider = Wait-Until 'the polling interval slider' { Find-ById $window "${prefix}UpdateSpeed" }
    $range = $slider.GetCurrentPattern($rangePattern)
    if ($range.Current.Minimum -ne 100 -or $range.Current.Maximum -ne 5000) {
        throw 'The polling interval slider has the wrong limits'
    }
    if ($range.Current.Value -ne 1500) { throw 'The polling interval defaults to a value other than 1500 ms' }
    $null = Wait-Until 'the 1500 ms readout' { (Read-Number $window) -eq 1500 }

    $range.SetValue(5000)
    $null = Wait-Until 'the updated 5000 ms readout' { (Read-Number $window) -eq 5000 }

    $choices = @(
        @{ Name = 'Theme'; Default = 'Use system setting'; New = 'Dark' }
        @{ Name = 'StartPage'; Default = 'Last opened'; New = 'WSL' }
        @{ Name = 'ByteUnits'; Default = 'KB, MB, GB'; New = 'KiB, MiB, GiB' }
        @{ Name = 'NetworkUnits'; Default = 'Kbps, Mbps, Gbps'; New = 'The size units above, per second' }
    )
    foreach ($choice in $choices) {
        $null = Wait-Until "the default $($choice.Name)" {
            (Read-Choice $window $choice.Name) -eq $choice.Default
        }
        if ((Get-Control $window $choice.Name).GetCurrentPattern($expandPattern).Current.ExpandCollapseState -ne 'Collapsed') {
            throw "$($choice.Name) must start collapsed"
        }
        Select-Choice $window $choice.Name $choice.New
        $null = Wait-Until "the selected $($choice.Name)" {
            (Read-Choice $window $choice.Name) -eq $choice.New
        }
    }

    foreach ($name in @('TemperatureValues', 'AccentNavigation', 'MonochromeNavigation')) {
        Assert-Toggle $window $name 'Off'
        (Get-Control $window $name).GetCurrentPattern($togglePattern).Toggle()
        Assert-Toggle $window $name 'On'
    }
    if ((Get-Control $window 'AccentNavigation').Current.IsEnabled) {
        throw 'The accent switch stays enabled when monochrome navigation is on'
    }

    (Get-Control $window 'SidebarCharts').GetCurrentPattern($expandPattern).Expand()
    foreach ($name in @('SidebarCpu', 'SidebarMemory', 'SidebarDisk', 'SidebarNetwork', 'SidebarGpu')) {
        Assert-Toggle $window $name 'On'
    }
    (Get-Control $window 'SidebarNetwork').GetCurrentPattern($togglePattern).Toggle()
    Assert-Toggle $window 'SidebarNetwork' 'Off'
    Assert-Toggle $window 'SidebarDisk' 'On'

    Select-Navigation $window 'Services'
    Select-Navigation $window 'Settings'
    foreach ($choice in $choices) {
        $null = Wait-Until "the retained $($choice.Name)" {
            (Read-Choice $window $choice.Name) -eq $choice.New
        }
    }
    foreach ($name in @('TemperatureValues', 'AccentNavigation', 'MonochromeNavigation')) {
        Assert-Toggle $window $name 'On'
    }
    $null = Wait-Until 'the retained polling interval' { (Read-Number $window) -eq 5000 }

    Write-Output 'PASS Settings choices, sidebar chart toggles, polling bounds and values retained after navigation'
}
