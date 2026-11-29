param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'processes-settings-selectors.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'search'
$env:UNIPROC_NATIVE_UI_ROUTE = 'ProcessesSettings'

$mark = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$selection = [System.Windows.Automation.SelectionPattern]::Pattern
$selectItem = [System.Windows.Automation.SelectionItemPattern]::Pattern
$defaults = @('pinned', 'app', 'background-third-party', 'wsl', 'background-microsoft',
    'windows-service', 'windows-kernel')
$moved = @('pinned', 'app', 'background-third-party', 'wsl', 'windows-service',
    'background-microsoft', 'windows-kernel')
$titles = @{
    pinned = 'Pinned'; app = 'Apps'; 'background-third-party' = 'Background processes'; wsl = 'WSL';
    'background-microsoft' = 'Background processes (Microsoft)'; 'windows-service' = 'Services';
    'windows-kernel' = 'Windows kernel'
}

function Get-SectionOrder($Group) {
    $labels = @(Get-SettingsLabels $Group @($titles.Values))
    foreach ($label in $labels) {
        $title = $label.Current.Name
        $titles.Keys | Where-Object { $titles[$_] -eq $title }
    }
}

function Get-Choice($Window) {
    Wait-Until 'the memory presentation combo box' { Find-ById $Window "${mark}MemoryValues" }
}

function Read-Choice($Window) {
    $pattern = (Get-Choice $Window).GetCurrentPattern($selection)
    $items = @($pattern.Current.GetSelection())
    if ($items.Count -eq 1) { $items[0].Current.Name }
}

function Find-ChoiceOption($Window, [string]$Name) {
    $element = [System.Windows.Automation.AutomationElement]
    $condition = [System.Windows.Automation.AndCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new($element::NameProperty, $Name),
        [System.Windows.Automation.PropertyCondition]::new($element::IsSelectionItemPatternAvailableProperty, $true))
    $tree = [System.Windows.Automation.TreeScope]::Descendants
    $candidate = (Get-Choice $Window).FindFirst($tree, $condition)
    if (!$candidate) { $candidate = $Window.FindFirst($tree, $condition) }
    if ($candidate) { $candidate.GetCurrentPattern($selectItem) }
}

Test-Fixture $Executable $PidFile {
    param($window)

    $group = Wait-Until 'the sections settings expander' { Find-ById $window "${mark}SectionsGroup" }
    $group.GetCurrentPattern($expand).Expand()
    $null = Wait-Until 'the default section order' { ((Get-SectionOrder $group) -join ',') -eq ($defaults -join ',') }

    $resetId = "${mark}ResetSections"
    $reset = Wait-Until 'the section reset button' { Find-ById $group $resetId }
    if ($reset.Current.IsEnabled) { throw 'Section reset is enabled before any change' }
    $up = Wait-Until 'Move Windows services up' {
        Find-SettingsRowControl $group 'windows-service' 'Services' "${mark}Up"
    }
    Invoke-Element $up
    $null = Wait-Until 'Windows services immediately before Microsoft background processes' {
        ((Get-SectionOrder $group) -join ',') -eq ($moved -join ',')
    }
    Invoke-Element (Wait-Until 'the enabled section reset button' {
        $element = Find-ById $group $resetId
        if ($element -and $element.Current.IsEnabled) { $element }
    })
    $null = Wait-Until 'default section order and a disabled reset' {
        ((Get-SectionOrder $group) -join ',') -eq ($defaults -join ',') -and
        !(Find-ById $group $resetId).Current.IsEnabled
    }
    $group.GetCurrentPattern($expand).Collapse()

    $null = Wait-Until 'Values selected by default' { (Read-Choice $window) -eq 'Values' }
    (Get-Choice $window).GetCurrentPattern($expand).Expand()
    $option = Wait-Until 'the Percents option' { Find-ChoiceOption $window 'Percents' }
    $option.Select()
    $null = Wait-Until 'Percents selected' { (Read-Choice $window) -eq 'Percents' }

    Invoke-Element (Wait-Until 'the Processes settings breadcrumb' { Find-ById $window "${mark}Back" })
    Invoke-Element (Wait-Until 'the Processes settings button' {
        Find-ById $window 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
    })
    $null = Wait-Until 'Percents restored on reopening settings' { (Read-Choice $window) -eq 'Percents' }
    Write-Output 'PASS Processes section reorder and reset, and memory display choice after reopening'
}
