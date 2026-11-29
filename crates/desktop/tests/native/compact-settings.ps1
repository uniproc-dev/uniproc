param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')
. (Join-Path $PSScriptRoot 'processes-settings-selectors.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'compact-settings'
$env:UNIPROC_NATIVE_UI_ROUTE = 'CompactSettings'

$compact = 'ui::pages::settings::compact::CompactSettingsMark::'
$table = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$select = [System.Windows.Automation.SelectionItemPattern]::Pattern
$selection = [System.Windows.Automation.SelectionPattern]::Pattern
$toggle = [System.Windows.Automation.TogglePattern]::Pattern

function Get-Control($Root, [string]$Id) {
    Wait-Until "the $Id control" { Find-ById $Root $Id }
}

function Read-Choice($Root, [string]$Id) {
    (Get-Control $Root "$compact$Id").GetCurrentPattern($selection).Current.GetSelection() |
        ForEach-Object { $_.Current.Name }
}

function Set-Choice($Root, [string]$Id, [string]$Choice) {
    $combo = Get-Control $Root "$compact$Id"
    $dropDown = $combo.GetCurrentPattern($expand)
    $dropDown.Expand()
    $item = Wait-Until "the $Choice option" { Find-ByName $combo $Choice }
    $item.GetCurrentPattern($select).Select()
    $null = Wait-Until "$Choice selected" { (Read-Choice $Root $Id) -eq $Choice }
    if ($dropDown.Current.ExpandCollapseState -eq 'Expanded') { $dropDown.Collapse() }
}

function Get-DiskVisibility($Columns) {
    $disk = Wait-Until 'the Disk visibility switch' {
        Find-SettingsRowControl $Columns 'app_contracts::features::processes::model::ProcessColumn::Disk' `
            'Disk' "${table}Shown"
    }
    $disk.GetCurrentPattern($toggle)
}

Test-Fixture $Executable $PidFile {
    param($window)

    foreach ($edge in @('Top', 'Right', 'Bottom', 'Left')) {
        Invoke-Element (Get-Control $window "$compact$edge")
        $null = Wait-Until "the $edge position becomes selected" {
            ((Find-ById $window "$compact$edge").Current.Name -replace '[\u2068\u2069]', '') -eq "$edge (selected)"
        }
    }

    if ((Read-Choice $window 'Monitor') -ne 'Keep current monitor') { throw 'Unexpected initial monitor policy' }
    Set-Choice $window 'Monitor' "Active window's monitor"
    Set-Choice $window 'Behavior' 'Shortcut only'

    $conflict = Get-Control $window "${compact}ShortcutError"
    if (($conflict.Current.Name -replace '[\u2068\u2069]', '') -ne 'This shortcut is unavailable. Ctrl+Alt+P still works.') {
        throw "Unexpected shortcut conflict text: $($conflict.Current.Name)"
    }

    Invoke-Element (Get-Control $window "${compact}Back")
    Invoke-Element (Get-Control $window 'ui::pages::settings::marks::SettingsMark::Compact')
    if ((Read-Choice $window 'Monitor') -ne "Active window's monitor" -or
        (Read-Choice $window 'Behavior') -ne 'Shortcut only') { throw 'Compact window choices changed after reopening' }

    $grouping = (Get-Control $window "${table}GroupByType").GetCurrentPattern($toggle)
    if ($grouping.Current.ToggleState -ne 'On') { throw 'Compact grouping should be on by default' }
    $grouping.Toggle()
    $null = Wait-Until 'compact grouping switched off' { $grouping.Current.ToggleState -eq 'Off' }

    $columns = Get-Control $window "${table}ColumnsGroup"
    $columns.GetCurrentPattern($expand).Expand()
    Scroll-Settings $columns 50
    $disk = Get-DiskVisibility $columns
    if ($disk.Current.ToggleState -ne 'Off') { throw 'Compact Disk must start hidden' }
    $disk.Toggle()
    $null = Wait-Until 'compact Disk shown' { (Get-DiskVisibility $columns).Current.ToggleState -eq 'On' }
    Invoke-Element (Get-Control $window "${table}ResetColumns")
    $null = Wait-Until 'compact Disk reset to hidden' { (Get-DiskVisibility $columns).Current.ToggleState -eq 'Off' }
}

Write-Output 'PASS compact edge, monitor and visibility controls, persisted choices, conflict message, and compact table settings'
