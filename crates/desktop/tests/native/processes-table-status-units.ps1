param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile -or !$env:GUINEA_UIA_HELPERS) { throw 'Use the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')

$step = [IO.Path]::GetTempFileName()
$processesTableActionLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'processes-table'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$env:UNIPROC_PROCESSES_TABLE_STEP = $step
$env:UNIPROC_NATIVE_UI_LOG = $processesTableActionLog
$settingsMark = 'ui::pages::settings::marks::SettingsMark::'
$processMark = 'ui::pages::processes::marks::ProcessesMark::'
$processSettings = 'ui::pages::processes::marks::ProcessesSettingsMark::'

function Read-Status($Window) {
    $root = Find-ById $Window 'ui::widgets::page::PageMark::Status'
    if (!$root) { $root = $Window }
    $element = [System.Windows.Automation.AutomationElement]
    $text = [System.Windows.Automation.PropertyCondition]::new(
        $element::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    $cache = [System.Windows.Automation.CacheRequest]::new()
    $cache.Add($element::NameProperty)
    $cache.Add($element::AutomationIdProperty)
    $cache.Add($element::BoundingRectangleProperty)
    $cache.Add($element::IsOffscreenProperty)
    $active = $cache.Activate()
    try {
        $result = @{}
        foreach ($item in $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $text)) {
            $current = $item.Cached
            if (!$current.IsOffscreen -and $current.AutomationId -ne "${processMark}StatusReserve") {
                $result[($current.Name -replace '[\u2066-\u2069]', '')] = $current.BoundingRectangle
            }
        }
        $result
    } finally {
        $active.Dispose()
    }
}

function Wait-Status($Window, [string[]]$Labels, [string]$Absent) {
    Wait-Until ($Labels -join ', ') {
        $status = Read-Status $Window
        if (@($Labels | Where-Object { !$status.ContainsKey($_) }).Count -eq 0 -and
            (!$Absent -or !$status.ContainsKey($Absent))) { $status }
    }
}

function Choose-Option($Window, [string]$Id, [string]$Name) {
    $box = Wait-Until $Id { Find-ById $Window $Id }
    $expander = $box.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
    $expander.Expand()
    $item = Wait-Until $Name { Find-ByName $box $Name }
    $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    $selection = $box.GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern)
    $null = Wait-Until "$Name selected" { @($selection.Current.GetSelection() | ForEach-Object { $_.Current.Name }) -contains $Name }
    if ($expander.Current.ExpandCollapseState -eq 'Expanded') { $expander.Collapse() }
}

function Read-NotepadRow($Window) {
    $name = Find-ByName $Window 'notepad.exe'
    if (!$name -or $name.Current.IsOffscreen) { return }
    $bounds = $name.Current.BoundingRectangle
    $element = [System.Windows.Automation.AutomationElement]
    $condition = [System.Windows.Automation.AndCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new($element::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text),
        [System.Windows.Automation.PropertyCondition]::new($element::IsOffscreenProperty, $false))
    $cache = [System.Windows.Automation.CacheRequest]::new()
    $cache.Add($element::NameProperty)
    $cache.Add($element::BoundingRectangleProperty)
    $active = $cache.Activate()
    try {
        $cells = foreach ($item in $Window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
            $cell = $item.Cached.BoundingRectangle
            $center = $cell.Top + $cell.Height / 2
            if (!$cell.IsEmpty -and $center -ge $bounds.Top -and $center -lt $bounds.Bottom -and $cell.Left -gt $bounds.Left) {
                @{ Left = $cell.Left; Name = ($item.Cached.Name -replace '[\u2066-\u2069]', '') }
            }
        }
        $cells | Sort-Object { $_.Left } | ForEach-Object { $_.Name }
    } finally {
        $active.Dispose()
    }
}

function Test-Rate([string]$Text, [string]$Unit, [double]$Expected) {
    if ($Text -cnotmatch ('^(\d+(?:\.\d+)?) ' + [regex]::Escape($Unit) + '$')) { return $false }
    $value = [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture)
    # The agent polls snapshots on a separate clock, so the measured rate can jitter.
    return [Math]::Abs($value - $Expected) -le $Expected * 0.2
}

function Wait-NotepadRates($Window, [string]$Unit, [double]$Network) {
    try {
        $null = Wait-Until "Notepad network near $Network $Unit and disk near 2.0 MB/s" {
            $rates = @(Read-NotepadRow $Window | Where-Object { $_ -cmatch ' (?:[KMG]?bps|[KMG]?B/s)$' })
            $rates.Count -eq 2 -and (Test-Rate $rates[0] $Unit $Network) -and (Test-Rate $rates[1] 'MB/s' 2.0)
        }
    } catch {
        $cells = @(Read-NotepadRow $Window)
        Write-Output "Visible Notepad row cells at timeout: [$($cells -join ' | ')]"
        throw
    }
}

function Wait-Memory($Window, [string]$Present, [string]$Absent) {
    $null = Wait-Until "memory header $Present instead of $Absent" {
        $header = Find-ById $Window 'ui::widgets::table::view::TableMark::ColumnsHeader'
        if (!$header) { $header = $Window }
        (Find-ByName $header $Present) -and !(Find-ByName $header $Absent)
    }
}

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)
        $pattern = $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern)
        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Maximized)
        $base = Wait-Status $window @('1 app', '7 background', '1 service', '0 kernel', '9 processes') '3 WSL'
        Wait-Memory $window '4.0 GB' '25.0%'
        Wait-NotepadRates $window 'Mbps' 10.0

        [IO.File]::WriteAllText($step, 'grown')
        $grown = Wait-Status $window @('1 app', '107 background', '1 service', '0 kernel', '109 processes') '3 WSL'
        foreach ($label in @('1 app', '1 service', '0 kernel')) {
            if ([Math]::Abs($base[$label].Left - $grown[$label].Left) -gt 1) {
                throw "Growing counts moved '$label'"
            }
        }
        if ([Math]::Abs($base['9 processes'].Left - $grown['109 processes'].Left) -gt 1) {
            throw 'Growing counts moved the total'
        }

        [IO.File]::WriteAllText($step, 'wsl')
        $null = Wait-Status $window @('1 app', '8 background', '1 service', '0 kernel', '3 WSL', '13 processes')
        $null = Wait-Until 'the WSL heading with its notes and a collapsed Ubuntu row' {
            $notes = Find-ById $window "${processMark}WslNotes"
            $notes -and ($notes.Current.Name -eq 'WSL') -and (Find-ByName $window 'Ubuntu') -and
                !(Find-ByName $window 'vmmemWSL') -and !(Find-ByName $window 'init')
        }

        Select-Navigation $window 'Settings'
        Choose-Option $window "${settingsMark}NetworkUnits" 'The size units above, per second'
        Select-Navigation $window 'Processes'
        Wait-NotepadRates $window 'MB/s' 1.2
        Select-Navigation $window 'Settings'
        Choose-Option $window "${settingsMark}ByteUnits" 'KiB, MiB, GiB'
        Select-Navigation $window 'Processes'
        Wait-Memory $window '4.0 GiB' '4.0 GB'
        Invoke-Element (Wait-Until 'Processes settings' { Find-ById $window "${processMark}OpenSettings" })
        Choose-Option $window "${processSettings}MemoryValues" 'Percents'
        Invoke-Element (Wait-Until 'the Processes breadcrumb' { Find-ById $window "${processSettings}Back" })
        Wait-Memory $window '25.0%' '4.0 GiB'
    }
    Write-Output 'PASS Processes status counts and alignment, WSL heading, memory and network units'
} finally {
    Remove-Item -LiteralPath $step, $processesTableActionLog
}
