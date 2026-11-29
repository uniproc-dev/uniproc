param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'processes-commands'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$actionLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_LOG = $actionLog
$mark = 'ui::pages::processes::marks::ProcessesMark::'

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        $null = Wait-Until 'a Processes fixture row' { Find-ByName $window 'SearchWorker.exe' }
        $endTask = Wait-Until 'End task' { Find-ById $window "${mark}EndTask" }
        if ($endTask.Current.IsEnabled) { throw 'End task is enabled before a process is selected' }
        if (@(Read-ActionLog $actionLog).Count -ne 0) { throw 'The fake shell got a request before Invoke' }
        Invoke-Element (Wait-Until 'Run new task' { Find-ById $window "${mark}RunNewTask" })
        $null = Wait-Until 'Run new task reaching the fake shell' { @(Read-ActionLog $actionLog).Count -gt 0 }
        $requests = @(Read-ActionLog $actionLog)
        if ($requests.Count -ne 1 -or $requests[0] -cne 'RunNewTask') {
            throw "Expected a single RunNewTask request, got [$($requests -join ', ')]"
        }
        Write-Output 'PASS Run new task reaches the fake shell with no selection'
    }
} finally {
    Remove-Item -LiteralPath $actionLog
}
