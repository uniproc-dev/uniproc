function Get-SettingsLabels($Group, [string[]]$Labels) {
    $nameProperty = [System.Windows.Automation.AutomationElement]::NameProperty
    $typeProperty = [System.Windows.Automation.AutomationElement]::ControlTypeProperty
    $textType = [System.Windows.Automation.ControlType]::Text
    $names = foreach ($label in $Labels) {
        [System.Windows.Automation.PropertyCondition]::new($nameProperty, $label)
    }
    $nameCondition = if ($Labels.Count -eq 1) { $names } else {
        [System.Windows.Automation.OrCondition]::new([System.Windows.Automation.Condition[]]$names)
    }
    $condition = [System.Windows.Automation.AndCondition]::new($nameCondition,
        [System.Windows.Automation.PropertyCondition]::new($typeProperty, $textType))
    $Group.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
}

function Find-SettingsRowControl($Group, [string]$RowId, [string]$RowLabel, [string]$ControlId) {
    $row = Find-ById $Group $RowId
    if ($row) {
        $control = Find-ById $row $ControlId
        if ($control) { return $control }
    }

    # The WinUI peer can flatten a marked Border. Match the actual row by its label and bounds.
    $label = @(Get-SettingsLabels $Group @($RowLabel))
    if ($label.Count -ne 1) { return }
    $labelBounds = $label[0].Current.BoundingRectangle
    if ($labelBounds.IsEmpty -or $labelBounds.Height -le 0) { return }
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $ControlId)
    $candidates = foreach ($element in $Group.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        $bounds = $element.Current.BoundingRectangle
        $center = $bounds.Top + $bounds.Height / 2
        if (!$bounds.IsEmpty -and $bounds.Height -gt 0 -and $bounds.Left -ge $labelBounds.Right -and
            $center -ge $labelBounds.Top -and $center -le $labelBounds.Bottom) { $element }
    }
    if (@($candidates).Count -eq 1) { $candidates }
}

function Scroll-Settings($Element, [double]$Percent) {
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    while ($Element) {
        [object]$scroll = $null
        if ($Element.TryGetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern, [ref]$scroll) -and
            $scroll.Current.VerticallyScrollable) {
            Scroll-Vertically $Element $Percent
            return
        }
        $Element = $walker.GetParent($Element)
    }
    throw 'No settings scroll viewer can scroll vertically'
}
