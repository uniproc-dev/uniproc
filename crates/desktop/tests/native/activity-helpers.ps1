$activity = 'ui::pages::activity::marks::ActivityMark::'
$groups = 'ui::pages::activity::marks::ActivityGroupsMark::'
$span = 'app_contracts::features::activity::model::Span::'
$gitSeries = 'git.exe ' + [char]0x00D7 + ' 3'
$toggle = [System.Windows.Automation.TogglePattern]::Pattern
$value = [System.Windows.Automation.ValuePattern]::Pattern
$select = [System.Windows.Automation.SelectionItemPattern]::Pattern
$expand = [System.Windows.Automation.ExpandCollapsePattern]::Pattern
$activityTextCondition = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::Text)
$activityNameCache = [System.Windows.Automation.CacheRequest]::new()
$activityNameCache.TreeFilter = [System.Windows.Automation.Automation]::RawViewCondition
$activityNameCache.Add([System.Windows.Automation.AutomationElement]::NameProperty)

function Get-Control($Root, [string]$Id) {
    Wait-Until $Id { Find-ById $Root $Id }
}

function Get-ActivityElementsWithNames($Root, $Condition) {
    $scope = $activityNameCache.Activate()
    try {
        $Root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $Condition)
    } finally {
        $scope.Dispose()
    }
}

function Find-ActivityText($Root, [string]$Name) {
    $direct = Find-ByName $Root $Name
    if ($direct) { return $direct }
    foreach ($text in (Get-ActivityElementsWithNames $Root $activityTextCondition)) {
        if (($text.Cached.Name -replace '[\u2068\u2069]', '') -ceq $Name) { return $text }
    }
}

function Set-ActivityQuery($Window, [string]$Query) {
    (Get-Control $Window ($activity + 'Search')).GetCurrentPattern($value).SetValue($Query)
}

function Open-ActivityMenu($Window) {
    if (!(Find-ById $Window ($activity + 'Went'))) {
        Invoke-Element (Get-Control $Window ($activity + 'Menu'))
    }
    $null = Get-Control $Window ($activity + 'Went')
}
