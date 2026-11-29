param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Use the private desktop runner for Processes overview cells' }
. $env:GUINEA_UIA_HELPERS

function Get-TextItems($Root) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Text)
    foreach ($text in $Root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        $current = $text.Current
        $bounds = $current.BoundingRectangle
        if (!$current.IsOffscreen -and !$bounds.IsEmpty -and $bounds.Width -gt 0 -and $current.Name) {
            [pscustomobject]@{
                Name = $current.Name -replace '[\u2066-\u2069]', ''
                Left = $bounds.Left
                Y = $bounds.Top + $bounds.Height / 2
                Bounds = $bounds
            }
        }
    }
}

function Get-RowValues($Items, [string]$Name, $FirstColumn) {
    $label = $Items | Where-Object Name -CEQ $Name | Sort-Object Left | Select-Object -First 1
    if (!$label) { throw "Missing row $Name" }
    $Items | Where-Object {
        $_.Y -gt $label.Bounds.Top -and $_.Y -lt $label.Bounds.Bottom -and
            # A right-aligned PID value sits near the end of its heading label.
            $_.Left -ge $FirstColumn.Left - 4
    } | Sort-Object Left | ForEach-Object Name
}

function Assert-Row($Items, [string]$Name, $FirstColumn, [string[]]$Expected) {
    $actual = @(Get-RowValues $Items $Name $FirstColumn)
    if (($actual -join '|') -cne ($Expected -join '|')) {
        throw "Expected $Name cells [$($Expected -join ', ')], got [$($actual -join ', ')]"
    }
}

$step = [IO.Path]::GetTempFileName()
$log = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'processes-overview-cases'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$env:UNIPROC_PROCESSES_POINTER_STEP = $step
$env:UNIPROC_NATIVE_UI_LOG = $log
$scroll = 'ui::widgets::table::view::TableMark::Scroll'

try {
    [IO.File]::WriteAllText($step, 'base')
    foreach ($case in @('Identity', 'Details')) {
        $env:UNIPROC_PROCESSES_OVERVIEW_CASE = $case
        Test-Fixture $Executable $PidFile {
            param($window)

            $table = Wait-Until 'the Processes scroll viewer' { Find-ById $window $scroll }
            $null = Wait-Until 'the two fixture rows' {
                (Find-ByName $table 'notepad.exe') -and (Find-ByName $table 'chrome.exe')
            }
            $heading = if ($case -eq 'Identity') { 'PID' } else { 'Status' }
            $first = Wait-Until "the $heading column" {
                Get-TextItems $window | Where-Object Name -CEQ $heading | Select-Object -First 1
            }
            $items = @(Get-TextItems $table)
            if ($case -eq 'Identity') {
                Assert-Row $items 'notepad.exe' $first @('10', 'notepad.exe')
                Assert-Row $items 'chrome.exe' $first @('chrome.exe')
            } else {
                Assert-Row $items 'notepad.exe' $first @(
                    'Suspended', 'Microsoft Windows', '"C:\Windows\notepad.exe" notes.txt', 'No')
                Assert-Row $items 'chrome.exe' $first @('Google LLC')
            }
        }
        Write-Output "PASS Processes $case cells on a single process and a group"
    }
} finally {
    Remove-Item -LiteralPath $step, $log
}
