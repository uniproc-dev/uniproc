param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'performance.ps1') -Executable $Executable -PidFile $PidFile -OverviewOnly
