param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'processes-pointer'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$step = [IO.Path]::GetTempFileName()
$log = [IO.Path]::GetTempFileName()
$env:UNIPROC_PROCESSES_POINTER_STEP = $step
$env:UNIPROC_NATIVE_UI_LOG = $log
$openSettings = 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
$marks = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$toggle = [System.Windows.Automation.TogglePattern]::Pattern

function Set-Grouping($Window, [string]$Initial, [string]$Final) {
    Invoke-Element (Wait-Until 'Processes settings' { Find-ById $Window $openSettings })
    $switch = Wait-Until 'the Group by type setting' { Find-ById $Window "${marks}GroupByType" }
    $choice = $switch.GetCurrentPattern($toggle)
    if ($choice.Current.ToggleState -ne $Initial) { throw "Group by type should start $Initial" }
    $choice.Toggle()
    $null = Wait-Until "Group by type is $Final" { $choice.Current.ToggleState -eq $Final }
    Invoke-Element (Wait-Until 'the overview breadcrumb' { Find-ById $Window "${marks}Back" })
}

function Test-Order($Window, [bool]$Grouped) {
    $notepad = Find-ByName $Window 'notepad.exe'
    $chrome = Find-ByName $Window 'chrome.exe'
    if (!$notepad -or !$chrome -or $notepad.Current.IsOffscreen -or $chrome.Current.IsOffscreen) {
        return $false
    }
    $appHeading = Find-ByName $Window 'Apps'
    $backgroundHeading = Find-ByName $Window 'Background processes'
    $appTop = $notepad.Current.BoundingRectangle.Top
    $groupTop = $chrome.Current.BoundingRectangle.Top
    if ($Grouped) {
        $appHeading -and $backgroundHeading -and $appTop -lt $groupTop
    } else {
        !$appHeading -and !$backgroundHeading -and $groupTop -lt $appTop
    }
}

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)
        $null = Wait-Until 'the app and background headings in the default order' { Test-Order $window $true }
        Set-Grouping $window 'On' 'Off'
        $null = Wait-Until 'the unsectioned table in CPU order' { Test-Order $window $false }
        Set-Grouping $window 'Off' 'On'
        $null = Wait-Until 'the restored category headings' { Test-Order $window $true }
        Write-Output 'PASS Processes grouping setting persisted and the table changed order and headings'
    }
} finally {
    Remove-Item -LiteralPath $step, $log
}
