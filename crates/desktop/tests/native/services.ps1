param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')

$serviceMark = 'ui::pages::services::marks::ServicesMark'
$settingsMark = 'ui::pages::services::marks::ServicesSettingsMark'
$scrollId = 'ui::widgets::table::view::TableMark::Scroll'
$togglePattern = [System.Windows.Automation.TogglePattern]::Pattern
$expandPattern = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$columnTitles = @{
    Name = 'Name'
    ImagePath = 'Command line'
    ServiceName = 'Service name'
}

function Find-ColumnLabel($Window, [string]$ColumnName) {
    $condition = [System.Windows.Automation.AndCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::NameProperty, $columnTitles[$ColumnName]),
        [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
            [System.Windows.Automation.ControlType]::Text))
    $Window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
}

function Find-ColumnControl($Window, [string]$ColumnName, [string]$Control) {
    # WinUI may flatten the marked Border. Use the text and the control on the same visible row.
    $label = Find-ColumnLabel $Window $ColumnName
    if (!$label) { return }
    $labelBounds = $label.Current.BoundingRectangle
    if ($labelBounds.IsEmpty -or $labelBounds.Height -le 0) { return }

    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, "${settingsMark}::$Control")
    foreach ($candidate in $Window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        $bounds = $candidate.Current.BoundingRectangle
        $midpoint = $bounds.Top + $bounds.Height / 2
        if (!$bounds.IsEmpty -and $bounds.Height -gt 0 -and $bounds.Left -ge $labelBounds.Right -and
            $midpoint -ge $labelBounds.Top -and $midpoint -le $labelBounds.Bottom) {
            return $candidate
        }
    }
}

function Open-ColumnSettings($Window) {
    Invoke-Element (Wait-Until 'Services settings button' { Find-ById $Window "${serviceMark}::OpenSettings" })
    $group = Wait-Until 'Services columns expander' { Find-ById $Window "${settingsMark}::ColumnsGroup" }
    $pattern = $group.GetCurrentPattern($expandPattern)
    if ($pattern.Current.ExpandCollapseState -eq [System.Windows.Automation.ExpandCollapseState]::Collapsed) {
        $pattern.Expand()
    }
}

function Test-ColumnBefore($Window, [string]$First, [string]$Second) {
    $firstLabel = Find-ColumnLabel $Window $First
    $secondLabel = Find-ColumnLabel $Window $Second
    if (!$firstLabel -or !$secondLabel) { return $false }
    $firstBounds = $firstLabel.Current.BoundingRectangle
    $secondBounds = $secondLabel.Current.BoundingRectangle
    $firstBounds.Height -gt 0 -and $secondBounds.Height -gt 0 -and $firstBounds.Top -lt $secondBounds.Top
}

function Wait-ColumnControl($Window, [string]$ColumnName, [string]$Control) {
    try {
        Wait-Until "$($columnTitles[$ColumnName]) column $Control control" {
            Find-ColumnControl $Window $ColumnName $Control
        }
    } catch {
        $condition = [System.Windows.Automation.OrCondition]::new(
            [System.Windows.Automation.PropertyCondition]::new(
                [System.Windows.Automation.AutomationElement]::NameProperty, $columnTitles[$ColumnName]),
            [System.Windows.Automation.PropertyCondition]::new(
                [System.Windows.Automation.AutomationElement]::AutomationIdProperty, "${settingsMark}::$Control"))
        $found = foreach ($element in $Window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
            $current = $element.Current
            "'$($current.Name)' ($($current.ControlType.ProgrammaticName), '$($current.AutomationId)') $($current.BoundingRectangle)"
        }
        throw "$($_.Exception.Message). Settings matches: [$($found -join '; ')]"
    }
}

$actionLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'services'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'
$env:UNIPROC_NATIVE_UI_LOG = $actionLog
try {
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'the first service row' { Find-ByName $window 'Fixture Service 001' }
        $scroll = Wait-Until 'the Services table scroll viewer' { Find-ById $window $scrollId }
        if (Find-ByName $window 'Fixture Service 128') { throw 'The last row is already realized' }
        $null = Wait-Until 'the last service row after scrolling' {
            $last = Find-ByName $window 'Fixture Service 128'
            if ($last) { return $last }

            $scroll = Find-ById $window $scrollId
            if ($scroll) {
                $pattern = $scroll.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
                if ($pattern.Current.VerticallyScrollable -and $pattern.Current.VerticalScrollPercent -lt 100) {
                    Scroll-Vertically $scroll 100
                }
            }
        }

        Invoke-Element (Wait-Until 'Run new task' { Find-ById $window "${serviceMark}::RunNewTask" })
        $null = Wait-Until 'the fake Run new task call' { @(Read-ActionLog $actionLog).Count -ge 1 }
        Invoke-Element (Wait-Until 'Open Services' { Find-ById $window "${serviceMark}::OpenServices" })
        $null = Wait-Until 'both fake toolbar calls' { @(Read-ActionLog $actionLog).Count -ge 2 }

        Write-Output 'Services: scroll and toolbar passed. Checking column settings.'
        Open-ColumnSettings $window
        $nameSwitch = Wait-ColumnControl $window 'Name' 'Shown'
        if ($nameSwitch.Current.IsEnabled) { throw 'The Name column switch can be modified' }

        $imageSwitch = Wait-ColumnControl $window 'ImagePath' 'Shown'
        $toggle = $imageSwitch.GetCurrentPattern($togglePattern)
        if ($toggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::Off) {
            throw 'The Command line column is visible by default'
        }
        $toggle.Toggle()
        $null = Wait-Until 'Command line became shown' {
            $item = Find-ColumnControl $window 'ImagePath' 'Shown'
            $item -and $item.GetCurrentPattern($togglePattern).Current.ToggleState -eq
                [System.Windows.Automation.ToggleState]::On
        }
        $move = Wait-ColumnControl $window 'ImagePath' 'Up'
        Invoke-Element $move
        $null = Wait-Until 'Command line ordered before Service name' {
            Test-ColumnBefore $window 'ImagePath' 'ServiceName'
        }

        Invoke-Element (Wait-Until 'return from Service settings' { Find-ById $window "${settingsMark}::Back" })
        Open-ColumnSettings $window
        $null = Wait-Until 'Command line still shown and ordered before Service name after reopening settings' {
            $item = Find-ColumnControl $window 'ImagePath' 'Shown'
            $item -and $item.GetCurrentPattern($togglePattern).Current.ToggleState -eq
                [System.Windows.Automation.ToggleState]::On -and
                (Test-ColumnBefore $window 'ImagePath' 'ServiceName')
        }

        Invoke-Element (Wait-Until 'reset columns' { Find-ById $window "${settingsMark}::ResetColumns" })
        $null = Wait-Until 'reset column visibility and order' {
            $item = Find-ColumnControl $window 'ImagePath' 'Shown'
            $item -and $item.GetCurrentPattern($togglePattern).Current.ToggleState -eq
                [System.Windows.Automation.ToggleState]::Off -and
                (Test-ColumnBefore $window 'ServiceName' 'ImagePath')
        }
    }
    $actual = @(Read-ActionLog $actionLog)
    $expected = @("shell`tRunNewTask", "launch`tservices.msc`t")
    if (($actual -join "`n") -cne ($expected -join "`n")) {
        throw "Expected exactly two fake toolbar calls, got [$($actual -join ', ')]"
    }
    Write-Output 'PASS Services toolbar, native scroll, and column settings'
} finally {
    Remove-Item -LiteralPath $actionLog
}
