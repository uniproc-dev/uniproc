param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'compact-native.ps1')
. (Join-Path $PSScriptRoot 'search-field.ps1')
. (Join-Path $PSScriptRoot 'action-log.ps1')
. (Join-Path $PSScriptRoot 'navigation.ps1')
. (Join-Path $PSScriptRoot 'processes-settings-selectors.ps1')

$env:UNIPROC_NATIVE_UI_TEST = 'compact-toggle'
$env:UNIPROC_NATIVE_UI_ROUTE = 'CompactSettings'
$toggleId = 'ui::pages::settings::compact::CompactSettingsMark::Show'
$behaviorId = 'ui::pages::settings::compact::CompactSettingsMark::Behavior'
$searchId = 'ui::widgets::list_search::ListSearchMark::SearchField'
$tableId = 'ui::widgets::table::view::TableMark::Scroll'
$settingsMark = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$panelGearId = 'ui::layouts::processes_panel::ProcessesPanelMark::Settings'
$expandPattern = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$selectionPattern = [System.Windows.Automation.SelectionPattern]::Pattern
$selectPattern = [System.Windows.Automation.SelectionItemPattern]::Pattern
$name = [System.Windows.Automation.AutomationElement]::NameProperty
$pidProperty = [System.Windows.Automation.AutomationElement]::ProcessIdProperty

function Find-Panel([int]$ProcessId) {
    $condition = [System.Windows.Automation.AndCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new($name, 'Processes'),
        [System.Windows.Automation.PropertyCondition]::new($pidProperty, $ProcessId))
    [System.Windows.Automation.AutomationElement]::RootElement.FindFirst(
        [System.Windows.Automation.TreeScope]::Children, $condition)
}

$traceLog = [IO.Path]::GetTempFileName()
$update = $traceLog + '.update'
$env:GUINEA_TRACE_RENDER_MS = '0'
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$env:UNIPROC_NATIVE_COMPACT_UPDATE = $update

try {
    Test-Fixture $Executable $PidFile {
        param($window)
        $behavior = Wait-Until 'the compact hide behavior choice' { Find-ById $window $behaviorId }
        $behavior.GetCurrentPattern($expandPattern).Expand()
        $shortcutOnly = Wait-Until 'the Shortcut only option' { Find-ByName $behavior 'Shortcut only' }
        $shortcutOnly.GetCurrentPattern($selectPattern).Select()
        $null = Wait-Until 'Shortcut only to become the selected behavior' {
            @($behavior.GetCurrentPattern($selectionPattern).Current.GetSelection() |
                ForEach-Object { $_.Current.Name }) -contains 'Shortcut only'
        }
        $dropDown = $behavior.GetCurrentPattern($expandPattern)
        if ($dropDown.Current.ExpandCollapseState -eq 'Expanded') { $dropDown.Collapse() }
        $toggle = Wait-Until 'the compact toggle on the Settings page' { Find-ById $window $toggleId }
        $processId = $window.Current.ProcessId
        Invoke-Element $toggle
        $panel = Wait-Until 'the separate compact window with its Processes list' {
            $candidate = Find-Panel $processId
            if ($candidate -and (Find-ByName $candidate 'SearchWorker.exe') -and
                (Find-ByName $candidate 'AnotherProcess.exe')) { $candidate }
        }
        $handle = [IntPtr]$panel.Current.NativeWindowHandle
        $tableRuntimeId = (Find-ById $panel $tableId).GetRuntimeId() -join ','
        if (([CompactNative]::GetWindowLongPtr($handle, -20).ToInt64() -band 0x80) -eq 0) {
            throw 'The compact window is missing WS_EX_TOOLWINDOW'
        }
        (Get-SearchEntry $panel).SetValue('SearchWorker')
        $null = Wait-Until 'the filtered compact table' {
            (Find-ByName $panel 'SearchWorker.exe') -and !(Find-ByName $panel 'AnotherProcess.exe')
        }

        Invoke-Element $toggle
        $null = Wait-Until 'the compact window going hidden' { ![CompactNative]::IsWindowVisible($handle) }
        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($update, 'add process')
        $null = Wait-Until 'the hidden Processes actor receiving the new report' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before |
                Where-Object { $_ -match '^push\t.*ProcessesState$' }).Count -ge 1
        }
        if ([CompactNative]::IsWindowVisible($handle) -or
            (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^render\t(?:.*::)?Processes$')) {
            throw 'Updating process rows redrew the compact table while it was hidden'
        }
        Invoke-Element $toggle
        $null = Wait-Until 'the same compact window reopening' { [CompactNative]::IsWindowVisible($handle) }
        $panel = Wait-Until 'the retained compact Search field' {
            $candidate = Find-Panel $processId
            if ($candidate -and (Find-ById $candidate $searchId)) { $candidate }
        }
        if ([IntPtr]$panel.Current.NativeWindowHandle -ne $handle) { throw 'Toggling replaced the compact HWND' }

        if ((Get-SearchEntry $panel).Current.Value -ne 'SearchWorker') {
            throw 'The compact filter was lost after reopening'
        }
        $null = Wait-Until 'the row reported while the compact window was hidden' {
            Find-ByName $panel 'SearchWorker-New.exe'
        }
        if (((Find-ById $panel $tableId).GetRuntimeId() -join ',') -ne $tableRuntimeId) {
            throw 'The compact table was recreated on show'
        }

        $mainHandle = $window.Current.NativeWindowHandle
        Select-Navigation $window 'Processes'
        $null = Wait-Until 'full process columns Disk and GPU' {
            (Find-ById $window $tableId) -and (Find-ByName $window 'Disk') -and (Find-ByName $window 'GPU')
        }
        if ((Find-ByName $panel 'Disk') -or (Find-ByName $panel 'GPU')) {
            throw 'Full table columns leaked into the compact profile'
        }
        Invoke-Element (Wait-Until 'the compact footer settings button' { Find-ById $panel $panelGearId })
        $null = Wait-Until 'compact settings in the original main window' {
            ($window.Current.NativeWindowHandle -eq $mainHandle) -and (Find-ById $window $toggleId)
        }
        $columns = Wait-Until 'the compact Columns settings group' { Find-ById $window "${settingsMark}ColumnsGroup" }
        $columns.GetCurrentPattern($expandPattern).Expand()
        Scroll-Settings $columns 50
        $disk = Wait-Until 'the compact Disk visibility switch' {
            Find-SettingsRowControl $columns 'app_contracts::features::processes::model::ProcessColumn::Disk' `
                'Disk' "${settingsMark}Shown"
        }
        $disk.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
        $null = Wait-Until 'Disk appearing in the still-visible compact table' {
            [CompactNative]::IsWindowVisible($handle) -and (Find-ByName $panel 'Disk')
        }
        if ((Get-SearchEntry $panel).Current.Value -ne 'SearchWorker') { throw 'Live column update cleared compact search' }
        Close-CompactWindow $handle
        $null = Wait-Until 'the panel HWND to close' { ![CompactNative]::IsWindow($handle) }
    }
} finally {
    Remove-Item -LiteralPath $traceLog, $update -ErrorAction SilentlyContinue
}

Write-Output 'PASS compact window retains its table and search, catches up after hide, and updates its own columns from the existing main window'
