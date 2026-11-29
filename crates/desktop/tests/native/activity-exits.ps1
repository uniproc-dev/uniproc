param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Activity'

. (Join-Path $PSScriptRoot 'activity-helpers.ps1')

$env:UNIPROC_ACTIVITY_EXITS_ONLY = '1'
Test-Fixture $Executable $PidFile {
    param($window)

    $null = Wait-Until 'the unnamed exit and the collapsed coded exit' {
        (Find-ActivityText $window 'Process 30') -and (Find-ActivityText $window 'coded.exe')
    }
    if (Find-ActivityText $window '30') { throw 'An unnamed exit shows a bare PID' }
    foreach ($item in (Get-ActivityElementsWithNames $window ([System.Windows.Automation.Condition]::TrueCondition))) {
        if (($item.Cached.Name -replace '[\u2068\u2069]', '') -match 'code 3') {
            throw 'The collapsed exit row exposes the exit code'
        }
    }
    Open-ActivityMenu $window
    (Get-Control $window ($activity + 'Went')).GetCurrentPattern($toggle).Toggle()
    $null = Get-Control $window ($activity + 'Empty')
    Write-Output 'PASS Activity unknown-exit label and empty state after hiding exits'
}
