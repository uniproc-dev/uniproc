param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][string]$TestComputer,
    [Parameter(Mandatory = $true)]
    [ValidateSet('HostedService', 'Focus', 'Protected', 'Pins', 'Headers', 'NameOnly', 'PidSort', 'WindowGroup', 'StatusBadges')]
    [string]$Case
)

$ErrorActionPreference = 'Stop'
if (![Environment]::UserInteractive -or $env:SESSIONNAME -eq 'Services' -or $env:COMPUTERNAME -ine $TestComputer) {
    throw 'Run inside the named interactive test VM'
}
$model = Get-CimInstance Win32_ComputerSystem
if ("$($model.Manufacturer) $($model.Model)" -notmatch '(?i)virtual machine|vmware|virtualbox|qemu|kvm|parallels') {
    throw 'The Processes overview pointer checks require a separate Windows test VM'
}
if (!$env:GUINEA_UIA_HELPERS) { throw 'Set GUINEA_UIA_HELPERS to the Guinea uia.ps1' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot '..\action-log.ps1')

$overviewLog = [IO.Path]::GetTempFileName()
$overviewStep = [IO.Path]::GetTempFileName()
$saved = @{}
$variables = @{
    UNIPROC_NATIVE_UI_TEST = 'processes-overview-cases'
    UNIPROC_NATIVE_UI_ROUTE = 'Processes'
    UNIPROC_NATIVE_UI_LOG = $overviewLog
    UNIPROC_PROCESSES_POINTER_STEP = $overviewStep
    UNIPROC_PROCESSES_OVERVIEW_CASE = $Case
}

try {
    [IO.File]::WriteAllText($overviewStep, 'base')
    foreach ($name in $variables.Keys) {
        $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $variables[$name], 'Process')
    }
    Test-Fixture $Executable '' {
        param($window)

        $label = if ($Case -eq 'StatusBadges') { 'chrome.exe' } else { 'notepad.exe' }
        $null = Wait-Until "the $Case fixture data ($label)" { Find-ByName $window $label }
        Write-Host "Complete the $Case checks in processes-overview-cases.md."
        Write-Host "Report control: $overviewStep"
        Write-Host "Fixture journal: $overviewLog"
        if ((Read-Host 'Return here and enter PASS only if each observation passed') -cne 'PASS') {
            throw "Processes overview case $Case failed the operator checks"
        }

        $events = @(Read-ActionLog $overviewLog)
        $actions = @($events | Where-Object { $_ -cmatch '^(rpc|shell|launch)\t' })
        $expected = switch ($Case) {
            'HostedService' {
                "shell`tWindow { handle: 1001, command: SwitchTo }"
                'rpc' + "`t" + 'ServiceStop { name: "Audiosrv" }'
                'shell' + "`t" + 'FileProperties("C:\\Service Fixtures\\host.exe")'
            }
            'Pins' {
                'shell' + "`t" + 'RevealFile("C:\\Process Fixtures\\notepad.exe")'
                'shell' + "`t" + 'FileProperties("C:\\Process Fixtures\\notepad.exe")'
            }
        }
        if (($actions -join "`n") -cne ($expected -join "`n")) {
            throw "Unexpected $Case requests [$($actions -join ', ')]"
        }
        if ($Case -eq 'Focus' -and ("window`tDeactivated" -cnotin $events -or "window`tPressedAway" -cnotin $events)) {
            throw 'Both real focus loss and outside presses must reach the window bus'
        }
        if ($Case -eq 'StatusBadges' -and "report`tbadges-cleared" -cnotin $events) {
            throw 'The case must include the status recovery report'
        }
    }
    Write-Output "PASS Processes $Case operator observations and fixture journal"
} finally {
    foreach ($name in $saved.Keys) {
        [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
    }
    Remove-Item -LiteralPath $overviewLog, $overviewStep
}
