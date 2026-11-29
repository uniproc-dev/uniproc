param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'processes-settings-selectors.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'search'
$env:UNIPROC_NATIVE_UI_ROUTE = 'ProcessesSettings'

$mark = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$column = 'app_contracts::features::processes::model::ProcessColumn::'
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$toggle = [System.Windows.Automation.TogglePattern]::Pattern
$defaults = @('Name', 'Pid', 'ProcessName', 'Cpu', 'Memory', 'Net', 'Disk', 'Gpu',
    'GpuMemory', 'Status', 'Publisher', 'User', 'CommandLine', 'ImagePath', 'GpuEngine',
    'Platform', 'Elevated', 'Isolation')
$visible = @('Name', 'Cpu', 'Memory', 'Net', 'Disk', 'Gpu')
$titles = @{
    Name = 'Name'; Pid = 'PID'; ProcessName = 'Process name'; Cpu = 'CPU'; Memory = 'Memory';
    Net = 'Network'; Disk = 'Disk'; Gpu = 'GPU'; GpuMemory = 'Dedicated GPU memory'; Status = 'Status';
    Publisher = 'Publisher'; User = 'User name'; CommandLine = 'Command line'; ImagePath = 'Image path name';
    GpuEngine = 'GPU engine'; Platform = 'Platform'; Elevated = 'Elevated'; Isolation = 'Isolation'
}

function Get-Group($Window, [string]$Name) {
    Wait-Until "the $Name settings expander" { Find-ById $Window "$mark$Name" }
}

function Get-ColumnControl($Window, [string]$Name, [string]$Control) {
    $group = Get-Group $Window 'ColumnsGroup'
    Wait-Until "$Control in the $Name column row" {
        Find-SettingsRowControl $group "$column$Name" $titles[$Name] "$mark$Control"
    }
}

function Get-ColumnOrder($Group) {
    $labels = @(Get-SettingsLabels $Group @($titles.Values))
    foreach ($label in $labels) {
        $title = $label.Current.Name
        $titles.Keys | Where-Object { $titles[$_] -eq $title }
    }
}

function Test-ColumnEnabled($Window, [string]$Name, [string]$Control, [bool]$Expected) {
    if ((Get-ColumnControl $Window $Name $Control).Current.IsEnabled -ne $Expected) {
        throw "$Name $Control enabled state was expected to be $Expected"
    }
}

function Get-Shown($Window, [string]$Name) {
    (Get-ColumnControl $Window $Name 'Shown').GetCurrentPattern($toggle)
}

Test-Fixture $Executable $PidFile {
    param($window)

    $columns = (Get-Group $window 'ColumnsGroup').GetCurrentPattern($expand)
    $sections = (Get-Group $window 'SectionsGroup').GetCurrentPattern($expand)
    if ($columns.Current.ExpandCollapseState -ne 'Collapsed' -or
        $sections.Current.ExpandCollapseState -ne 'Collapsed') { throw 'Settings groups must start collapsed' }
    $columns.Expand()

    $null = Wait-Until 'default column order' {
        ((Get-ColumnOrder (Get-Group $window 'ColumnsGroup')) -join ',') -eq ($defaults -join ',')
    }
    foreach ($name in @('Name', 'Pid', 'Cpu')) {
        $expected = if ($name -in $visible) { 'On' } else { 'Off' }
        if ((Get-Shown $window $name).Current.ToggleState -ne $expected) {
            throw "$name is expected to start $expected"
        }
    }
    Test-ColumnEnabled $window 'Name' 'Shown' $false
    Test-ColumnEnabled $window 'Name' 'Up' $false
    Test-ColumnEnabled $window 'Name' 'Down' $false
    Test-ColumnEnabled $window 'Pid' 'Up' $false
    Test-ColumnEnabled $window 'Pid' 'Down' $true
    Test-ColumnEnabled $window 'Disk' 'Down' $true
    Scroll-Settings (Get-Group $window 'ColumnsGroup') 100
    Test-ColumnEnabled $window ($defaults[-1]) 'Down' $false
    Scroll-Settings (Get-Group $window 'ColumnsGroup') 0

    $resetId = "${mark}ResetColumns"
    $reset = Wait-Until 'the column reset button' { Find-ById $window $resetId }
    if ($reset.Current.IsEnabled) { throw 'Column reset is enabled before any change' }

    Invoke-Element (Get-ColumnControl $window 'Cpu' 'Down')
    $moved = @($defaults.Clone())
    $moved[3] = 'Memory'
    $moved[4] = 'Cpu'
    $null = Wait-Until 'Memory immediately before CPU' {
        ((Get-ColumnOrder (Get-Group $window 'ColumnsGroup')) -join ',') -eq ($moved -join ',')
    }

    foreach ($expected in @('On', 'Off', 'On')) {
        (Get-Shown $window 'Pid').Toggle()
        $null = Wait-Until "PID visibility $expected" { (Get-Shown $window 'Pid').Current.ToggleState -eq $expected }
        if ((Get-Group $window 'ColumnsGroup').GetCurrentPattern($expand).Current.ExpandCollapseState -ne 'Expanded' -or
            (Get-Group $window 'SectionsGroup').GetCurrentPattern($expand).Current.ExpandCollapseState -ne 'Collapsed') {
            throw 'A column redraw changed the state of an expander'
        }
    }

    Invoke-Element (Wait-Until 'the enabled column reset button' {
        $element = Find-ById $window $resetId
        if ($element -and $element.Current.IsEnabled) { $element }
    })
    $null = Wait-Until 'default column order, hidden PID, and a disabled reset' {
        ((Get-ColumnOrder (Get-Group $window 'ColumnsGroup')) -join ',') -eq ($defaults -join ',') -and
        (Get-Shown $window 'Pid').Current.ToggleState -eq 'Off' -and
        !(Find-ById $window $resetId).Current.IsEnabled
    }
    (Get-Group $window 'ColumnsGroup').GetCurrentPattern($expand).Collapse()
    $null = Wait-Until 'the collapsed column settings' {
        (Get-Group $window 'ColumnsGroup').GetCurrentPattern($expand).Current.ExpandCollapseState -eq 'Collapsed'
    }
    Write-Output 'PASS Processes column defaults, move boundaries, reset, and expander state through redraws'
}
