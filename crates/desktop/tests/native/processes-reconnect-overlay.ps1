param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$step = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $step
$connecting = 'Connecting' + [char]0x2026
$retrying = 'Can' + [char]0x2019 + 't reach the service. Still trying.'
$tableId = 'ui::widgets::table::view::TableMark::Scroll'
$splashId = 'ui::layouts::splash::SplashMark::Splash'

function Wait-RetryOverlay($Window) {
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (Find-ByName $Window $retrying) { return }
        if ($fixture.HasExited) { throw 'The fixture exited while waiting to retry' }
        Start-Sleep -Milliseconds 100
    } until ($deadline.Elapsed.TotalSeconds -ge 30)
    throw 'The service retry overlay did not appear'
}

function Assert-RetainedRows($Window, [string]$Stage) {
    $table = Find-ById $Window $tableId
    $row = Find-ByName $Window 'memory-example-0.exe'
    if (!$table -or !$row -or $row.Current.IsOffscreen) { throw "Processes lost its visible rows during $Stage" }
    if (Find-ById $Window $splashId) { throw "The startup screen came back during $Stage" }
}

try {
    [IO.File]::WriteAllText($step, 'base')
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'the Processes table before disconnect' {
            if (Find-ByName $window 'memory-example-0.exe') { Find-ById $window $tableId }
        }
        if ((Find-ByName $window $connecting) -or (Find-ByName $window $retrying)) {
            throw 'A connected window shows a retry overlay'
        }
        [IO.File]::WriteAllText($step, 'disconnect')
        $null = Wait-Until 'the reconnecting message' { Find-ByName $window $connecting }
        Assert-RetainedRows $window 'Connecting'
        Wait-RetryOverlay $window
        Assert-RetainedRows $window 'Retrying'
        [IO.File]::WriteAllText($step, 'reconnect')
        $null = Wait-Until 'the recovered service and fresh CPU sample' {
            (Find-ByName $window '45.0%') -and !(Find-ByName $window $connecting) -and
                !(Find-ByName $window $retrying)
        }
        Assert-RetainedRows $window 'Recovery'
        Write-Output 'PASS Processes keeps its last rows visible through service loss, retry and recovery'
    }
} finally {
    Remove-Item -LiteralPath $step
}
