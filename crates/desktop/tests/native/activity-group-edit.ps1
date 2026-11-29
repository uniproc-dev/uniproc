param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'activity-helpers.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'ActivityGroups'

function Find-GroupCard($Window, [string]$Name) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, ($groups + 'Group'))
    foreach ($card in $Window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        if (Find-ActivityText $card $Name) { return $card }
    }
}

Test-Fixture $Executable $PidFile {
    param($window)

    (Get-Control $window ($groups + 'NewName')).GetCurrentPattern($value).SetValue('Build')
    Invoke-Element (Wait-Until 'the enabled Add button' {
        $add = Find-ById $window ($groups + 'Add')
        if ($add -and $add.Current.IsEnabled) { $add }
    })

    $build = Wait-Until 'the new Build card' { Find-GroupCard $window 'Build' }
    $builtIn = Wait-Until 'the Windows background card' { Find-GroupCard $window 'Windows background' }
    $builtInTop = $builtIn.Current.BoundingRectangle.Top
    if ($build.Current.BoundingRectangle.Top -le $builtInTop) {
        throw 'Build was not appended after Windows background'
    }

    $build.GetCurrentPattern($expand).Expand()
    $null = Get-Control $build ($groups + 'Name')
    Invoke-Element (Get-Control $build ($groups + 'Up'))
    $build = Wait-Until 'Build before Windows background' {
        $card = Find-GroupCard $window 'Build'
        $background = Find-GroupCard $window 'Windows background'
        if ($card -and $background -and
            $card.Current.BoundingRectangle.Top -lt $background.Current.BoundingRectangle.Top) { $card }
    }

    Invoke-Element (Get-Control $build ($groups + 'Down'))
    $build = Wait-Until 'Build after Windows background again' {
        $card = Find-GroupCard $window 'Build'
        $background = Find-GroupCard $window 'Windows background'
        if ($card -and $background -and
            $card.Current.BoundingRectangle.Top -gt $background.Current.BoundingRectangle.Top) { $card }
    }

    Invoke-Element (Get-Control $build ($groups + 'Delete'))
    $null = Wait-Until 'only the original card' {
        (Find-GroupCard $window 'Windows background') -and !(Find-GroupCard $window 'Build')
    }
    Write-Output 'PASS Activity group editor moves a named group both ways and deletes it'
}
