param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'wsl'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Wsl'
$scanFile = [IO.Path]::GetTempFileName()
$env:UNIPROC_WSL_SCAN_FILE = $scanFile
$indicator = 'ui::pages::wsl::marks::WslMark::SelectedIndicator'
$scrollId = 'ui::widgets::table::view::TableMark::Scroll'

function Assert-DistroOrder($Window, [string[]]$Names) {
    $previous = [double]::NegativeInfinity
    foreach ($name in $Names) {
        $row = Wait-Until "the laid-out $name distribution" {
            $item = Find-ByName $Window $name
            if ($item -and !$item.Current.BoundingRectangle.IsEmpty -and
                $item.Current.BoundingRectangle.Height -gt 0) { $item }
        }
        $bounds = $row.Current.BoundingRectangle
        if ($bounds.Top -le $previous) { throw "Unexpected row position for $name" }
        $previous = $bounds.Top
    }
}

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        Assert-DistroOrder $window @('Alpha', 'Beta', 'Gamma')
        $table = Wait-Until 'the native WSL table' { Find-ById $window $scrollId }
        $tableIdentity = $table.GetRuntimeId() -join ','
        if (Find-ByName $window 'Aardvark') { throw 'The new distro is already present before the rescan' }
        if (Find-ById $window $indicator) { throw 'The list starts with a selected distribution' }

        $windowPattern = $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern)
        $windowPattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
        $null = Wait-Until 'the minimized WSL fixture window' {
            $windowPattern.Current.WindowVisualState.ToString() -eq 'Minimized'
        }
        [IO.File]::WriteAllText($scanFile, 'rescan')
        $null = Wait-Until 'the scanner reading the new data while minimized' {
            [IO.File]::ReadAllText($scanFile) -eq 'scanned'
        }
        if ($windowPattern.Current.WindowVisualState.ToString() -ne 'Minimized') {
            throw 'The window was restored before the scan completed'
        }

        $windowPattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
        $null = Wait-Until 'the restored WSL fixture window' {
            $windowPattern.Current.WindowVisualState.ToString() -eq 'Normal'
        }
        Assert-DistroOrder $window @('Aardvark', 'Alpha', 'Beta', 'Gamma')
        $restoredTable = Wait-Until 'the restored WSL table' { Find-ById $window $scrollId }
        if (($restoredTable.GetRuntimeId() -join ',') -cne $tableIdentity) {
            throw 'Restoring the window replaced the WSL table'
        }
        Write-Output 'PASS WSL rescan while minimized and updated order after restoring'
    }
} finally {
    [IO.File]::Delete($scanFile)
}
