param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$step = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $step
$headerId = 'ui::widgets::table::view::TableMark::ColumnsHeader'

function Select-Option($Window, [string]$Id, [string]$Name) {
    $box = Wait-Until "the option control $Id" { Find-ById $Window $Id }
    $expander = $box.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
    $expander.Expand()
    $item = Wait-Until "the $Name option" { Find-ByName $box $Name }
    $select = $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
    $select.Select()
    $selection = $box.GetCurrentPattern([System.Windows.Automation.SelectionPattern]::Pattern)
    $null = Wait-Until "the selection of $Name" {
        $names = @($selection.Current.GetSelection() | ForEach-Object { $_.Current.Name })
        $names -contains $Name
    }
    if ($expander.Current.ExpandCollapseState -eq 'Expanded') { $expander.Collapse() }
}

function Assert-MemoryHeader($Window, [string]$Value, [string]$Previous) {
    $null = Wait-Until "the Processes table showing $Value in the memory header" {
        if (!(Find-ByName $Window 'memory-example-0.exe')) { return }
        $header = Find-ById $Window $headerId
        if (!$header) { $header = $Window }
        (Find-ByName $header $Value) -and !(Find-ByName $header $Previous)
    }
}

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)

        Assert-MemoryHeader $window '5.0 GB' '62.5%'
        Select-Navigation $window 'Settings'
        Select-Option $window 'ui::pages::settings::marks::SettingsMark::ByteUnits' 'KiB, MiB, GiB'
        Select-Navigation $window 'Processes'
        Assert-MemoryHeader $window '5.0 GiB' '5.0 GB'

        Invoke-Element (Wait-Until 'the Processes settings button' {
            Find-ById $window 'ui::pages::processes::marks::ProcessesMark::OpenSettings'
        })
        Select-Option $window 'ui::pages::processes::marks::ProcessesSettingsMark::MemoryValues' 'Percents'
        Invoke-Element (Wait-Until 'the Processes breadcrumb' {
            Find-ById $window 'ui::pages::processes::marks::ProcessesSettingsMark::Back'
        })
        Assert-MemoryHeader $window '62.5%' '5.0 GiB'
        Write-Output 'PASS Processes memory header follows the total and the selected units'
    }
} finally {
    Remove-Item -LiteralPath $step
}
