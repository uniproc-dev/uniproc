param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'system.ps1') -Executable $Executable -PidFile $PidFile -Case missing-pin
