function Get-SearchEntry($Window) {
    $id = 'ui::widgets::list_search::ListSearchMark::SearchField'
    $field = Wait-Until 'the search field' { Find-ById $Window $id }
    $value = [System.Windows.Automation.ValuePattern]::Pattern
    [object]$pattern = $null
    if (!$field.TryGetCurrentPattern($value, [ref]$pattern)) {
        $condition = [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
            [System.Windows.Automation.ControlType]::Edit)
        $editor = $field.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if (!$editor -or !$editor.TryGetCurrentPattern($value, [ref]$pattern)) {
            throw 'The search editor has no Value pattern'
        }
    }
    $pattern
}
