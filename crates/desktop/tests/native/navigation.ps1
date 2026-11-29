function Select-Navigation($Window, [string]$Name) {
    $select = [System.Windows.Automation.SelectionItemPattern]::Pattern
    $item = Wait-Until "$Name navigation item" {
        Find-ById $Window "ui::layouts::shell::ShellNav::$Name"
    }
    $item.GetCurrentPattern($select).Select()
}
