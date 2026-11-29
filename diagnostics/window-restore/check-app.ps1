param([string]$OutputDirectory, [ValidateSet('gdi', 'dxgi')][string]$CaptureMode = 'gdi')
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$binary = Join-Path $workspace 'target/debug/uniproc.exe'
$env:LOCALAPPDATA = 'C:\Users\ignat\AppData\Local'
$env:UNIPROC_NO_DEVTOOLS = '1'
$env:UNIPROC_WINDOW_TIMING = '1'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RestoreProbeClose {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, UIntPtr wparam, IntPtr lparam);
}
'@
foreach ($route in @('Processes', 'Performance', 'Activity')) {
    $directory = Join-Path $OutputDirectory $route
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
    $env:UNIPROC_PROFILE_ROUTE = $route
    $application = Start-Process -FilePath $binary -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardError (Join-Path $directory 'application.stderr.log') -RedirectStandardOutput (Join-Path $directory 'application.stdout.log') -PassThru
    $null = $application.Handle
    $application.Id | Set-Content -LiteralPath (Join-Path $directory 'application.pid')
    [Threading.Thread]::Sleep(3000)
    $application.Refresh()
    if ($application.HasExited) { throw 'The test copy exited before its window was ready.' }
    $window = $application.MainWindowHandle
    & (Join-Path $PSScriptRoot 'record-existing.ps1') -TargetPid $application.Id -WindowHandle $window.ToInt64() -OutputDirectory (Join-Path $directory 'capture') -CaptureMode $CaptureMode
    if (-not [RestoreProbeClose]::PostMessage($window, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero)) { throw 'Cannot close the test window.' }
    if (-not $application.WaitForExit(10000)) { throw 'The test application did not finish.' }
    Write-Output "Verified $route recording"
}
$env:UNIPROC_PROFILE_ROUTE = 'Processes'
$application = Start-Process -FilePath $binary -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardError (Join-Path $OutputDirectory 'current.stderr.log') -RedirectStandardOutput (Join-Path $OutputDirectory 'current.stdout.log') -PassThru
$application.Id | Set-Content -LiteralPath (Join-Path $OutputDirectory 'current.pid')
