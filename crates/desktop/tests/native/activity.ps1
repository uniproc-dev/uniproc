param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Activity'

. (Join-Path $PSScriptRoot 'activity-helpers.ps1')

$env:UNIPROC_ACTIVITY_EXITS_ONLY = '0'

Test-Fixture $Executable $PidFile {
    param($window)

    Set-ActivityQuery $window 'tool.exe'
    $null = Wait-Until 'the collapsed tool row and its lifetime' {
        (Find-ActivityText $window 'tool.exe') -and (Find-ActivityText $window '340 ms')
    }
    if (Find-ActivityText $window 'tool.exe --check') { throw 'The collapsed row shows its command line' }
    Set-ActivityQuery $window 'slow.exe'
    $null = Wait-Until 'the slow process lifetime' {
        (Find-ActivityText $window 'slow.exe') -and (Find-ActivityText $window '6 min')
    }

    Set-ActivityQuery $window 'git.exe'
    $null = Wait-Until 'three repeats grouped together' { Find-ActivityText $window $gitSeries }
    Open-ActivityMenu $window
    (Get-Control $window ($activity + 'Series')).GetCurrentPattern($toggle).Toggle()
    $gitName = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, 'git.exe')
    $null = Wait-Until 'three separate Git rows' {
        ($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $gitName).Count -eq 3) -and
            !(Find-ActivityText $window $gitSeries)
    }
    Write-Output 'Activity labels, lifetimes and repeats checked'

    Open-ActivityMenu $window
    $choices = @('HalfMinute', 'FiveMinutes', 'Quarter', 'HalfHour', 'Hour', 'Day', 'Connected')
    $null = Wait-Until 'all seven span choices' {
        foreach ($choice in $choices) {
            if (!(Find-ById $window ($span + $choice))) { return $false }
        }
        return $true
    }
    $day = (Get-Control $window ($span + 'Day')).GetCurrentPattern($select)
    $day.Select()
    $null = Wait-Until 'the selected 24-hour span' {
        $radio = Find-ById $window ($span + 'Day')
        $radio -and $radio.GetCurrentPattern($select).Current.IsSelected
    }
    Write-Output 'Activity span choices checked'

    Invoke-Element (Get-Control $window ($activity + 'ManageGroups'))
    $builtIn = Get-Control $window ($groups + 'Group')
    $null = Get-Control $builtIn ($groups + 'BuiltIn')
    $null = Get-Control $builtIn ($groups + 'Shown')
    $builtIn.GetCurrentPattern($expand).Expand()
    $null = Get-Control $builtIn ($groups + 'Rule')
    foreach ($action in @('Name', 'Delete', 'Up', 'Down')) {
        if (Find-ById $builtIn ($groups + $action)) { throw "The built-in card exposes $action" }
    }
    $builtIn.GetCurrentPattern($expand).Collapse()

    $newName = (Get-Control $window ($groups + 'NewName')).GetCurrentPattern($value)
    if ((Get-Control $window ($groups + 'Add')).Current.IsEnabled) { throw 'Add is enabled without a name' }
    $newName.SetValue('   ')
    $null = Wait-Until 'whitespace in the new name' { $newName.Current.Value -ceq '   ' }
    if ((Get-Control $window ($groups + 'Add')).Current.IsEnabled) { throw 'Add accepts a blank name' }
    $newName.SetValue('  Build  ')
    Invoke-Element (Wait-Until 'enabled Add' {
        $add = Find-ById $window ($groups + 'Add')
        if ($add -and $add.Current.IsEnabled) { $add }
    })
    $null = Wait-Until 'the new group and reset name editor' {
        (Find-ActivityText $window 'Build') -and $newName.Current.Value -ceq ''
    }
    $null = Wait-Until 'Build after Windows background with no rules' {
        $builtInName = Find-ActivityText $window 'Windows background'
        $buildName = Find-ActivityText $window 'Build'
        $builtInName -and $buildName -and
            $buildName.Current.BoundingRectangle.Top -gt $builtInName.Current.BoundingRectangle.Top -and
            (Find-ActivityText $window '0 rules')
    }

    $shown = (Get-Control $builtIn ($groups + 'Shown')).GetCurrentPattern($toggle)
    $shown.Toggle()
    $null = Wait-Until 'the built-in group switched off' { $shown.Current.ToggleState.ToString() -eq 'Off' }
    Write-Output 'Activity group controls checked'

    Invoke-Element (Get-Control $window ($groups + 'Back'))
    Set-ActivityQuery $window 'taskhostw.exe'
    $null = Get-Control $window ($activity + 'Empty')
    Invoke-Element (Get-Control $window ($activity + 'LegendGroup'))
    $null = Wait-Until 'the group restored by the legend' { Find-ActivityText $window 'taskhostw.exe' }
    Invoke-Element (Get-Control $window ($activity + 'LegendGroup'))
    $null = Get-Control $window ($activity + 'Empty')

    Set-ActivityQuery $window 'earlier.exe'
    $null = Wait-Until 'the older event in the selected span' { Find-ActivityText $window 'earlier.exe' }
    Invoke-Element (Get-Control $window ($activity + 'LegendOther'))
    $null = Get-Control $window ($activity + 'Empty')
    Write-Output 'PASS Activity labels, lifetimes, repeats, span, group controls, breadcrumb and legend'
}
