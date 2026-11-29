param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Processes view modes through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'processes-settings-selectors.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'processes-pointer'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$env:UNIPROC_PROCESSES_TREE_FIXTURE = '1'
$step = [IO.Path]::GetTempFileName()
$log = [IO.Path]::GetTempFileName()
$env:UNIPROC_PROCESSES_POINTER_STEP = $step
$env:UNIPROC_NATIVE_UI_LOG = $log
$mark = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$settings = 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
$element = [System.Windows.Automation.AutomationElement]
$descendants = [System.Windows.Automation.TreeScope]::Descendants
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$selection = [System.Windows.Automation.SelectionPattern]::Pattern
$selectionItem = [System.Windows.Automation.SelectionItemPattern]::Pattern
$toggle = [System.Windows.Automation.TogglePattern]::Pattern

function Open-Settings($Window) {
    Invoke-Element (Wait-Until 'Processes settings button' { Find-ById $Window $settings })
    Wait-Until 'process view mode selector' { Find-ById $Window ($mark + 'ViewMode') }
}

function Back-ToProcesses($Window) {
    Invoke-Element (Wait-Until 'Processes settings breadcrumb' {
        Find-ById $Window ($mark + 'Back')
    })
}

function Get-Mode($ComboBox) {
    $items = @($ComboBox.GetCurrentPattern($selection).Current.GetSelection())
    if ($items.Count -eq 1) { $items[0].Current.Name }
}

function Set-Mode($Window, $ComboBox, [string]$Name) {
    $condition = [System.Windows.Automation.AndCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new($element::NameProperty, $Name),
        [System.Windows.Automation.PropertyCondition]::new($element::IsSelectionItemPatternAvailableProperty, $true))
    $ComboBox.GetCurrentPattern($expand).Expand()
    $item = Wait-Until "view mode $Name" {
        $candidate = $ComboBox.FindFirst($descendants, $condition)
        if ($candidate) { $candidate } else { $Window.FindFirst($descendants, $condition) }
    }
    $item.GetCurrentPattern($selectionItem).Select()
    $null = Wait-Until "$Name selected" {
        $updated = Find-ById $Window ($mark + 'ViewMode')
        $updated -and (Get-Mode $updated) -ceq $Name
    }
}

function Set-Grouped($Window, [bool]$On) {
    $grouping = Wait-Until 'the Group by type switch' { Find-ById $Window ($mark + 'GroupByType') }
    $pattern = $grouping.GetCurrentPattern($toggle)
    if (($pattern.Current.ToggleState.ToString() -eq 'On') -ne $On) { $pattern.Toggle() }
    $null = Wait-Until "Group by type = $On" { ($pattern.Current.ToggleState.ToString() -eq 'On') -eq $On }
}

function Wait-Table($Window, [int]$ChromeRows, [bool]$Grouped, [bool]$WorkerVisible) {
    $null = Wait-Until "$ChromeRows Chrome rows, grouped=$Grouped, worker visible=$WorkerVisible" {
        if (!(Find-ById $Window $settings) -or !(Find-ByName $Window 'fixture-launcher.exe')) { return $false }
        $table = Find-ById $Window 'ui::widgets::table::view::TableMark::Scroll'
        if (!$table) { $table = $Window }
        $chrome = @(Get-SettingsLabels $table @('chrome.exe') | Where-Object { !$_.Current.IsOffscreen })
        $sections = @(Get-SettingsLabels $table @('Apps', 'Background processes') | Where-Object { !$_.Current.IsOffscreen })
        $worker = Find-ByName $table 'fixture-worker.exe'
        $chrome.Count -eq $ChromeRows -and ($sections.Count -gt 0) -eq $Grouped -and
            [bool]($worker -and !$worker.Current.IsOffscreen) -eq $WorkerVisible
    }
}

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)

        Wait-Table $window 1 $true $true
        $mode = Open-Settings $window
        Set-Mode $window $mode 'Flat view'
        Back-ToProcesses $window
        Wait-Table $window 3 $true $true

        $mode = Open-Settings $window
        if ((Get-Mode $mode) -cne 'Flat view') { throw 'Flat view was not retained when reopening settings' }
        Set-Grouped $window $false
        Back-ToProcesses $window
        Wait-Table $window 3 $false $true

        $mode = Open-Settings $window
        Set-Mode $window $mode 'Process tree'
        Back-ToProcesses $window
        Wait-Table $window 3 $false $false

        $mode = Open-Settings $window
        if ((Get-Mode $mode) -cne 'Process tree') { throw 'Tree was not retained when reopening settings' }
        Set-Grouped $window $true
        Back-ToProcesses $window
        Wait-Table $window 3 $true $false

        $mode = Open-Settings $window
        Set-Mode $window $mode 'Group by app'
        Back-ToProcesses $window
        Wait-Table $window 1 $true $true
        $mode = Open-Settings $window
        if ((Get-Mode $mode) -cne 'Group by app') { throw 'Group by app was not retained' }
    }
    Write-Output 'PASS Processes view modes, independent category grouping, and cached settings'
} finally {
    Remove-Item -LiteralPath $step, $log
}
