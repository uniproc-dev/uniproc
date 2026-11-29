param([string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$binary = Join-Path $workspace 'diagnostics/reactor-ui/target/debug/window-restore-probe.exe'
$ffmpeg = 'C:\Users\ignat\AppData\Local\Microsoft\WinGet\Links\ffmpeg.exe'
$env:LOCALAPPDATA = 'C:\Users\ignat\AppData\Local'
$env:RESTORE_TITLEBAR = '1'
$modes = @(
    @{name='mica-static'; mica=$true; transparent=$true; empty=$false},
    @{name='mica-leaf'; mica=$true; transparent=$true; empty=$true},
    @{name='opaque-leaf'; mica=$false; transparent=$false; empty=$true},
    @{name='transparent-static'; mica=$false; transparent=$true; empty=$false}
)
foreach ($mode in $modes) {
    $directory = Join-Path $OutputDirectory $mode.name
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
    foreach ($setting in @{RESTORE_MICA=$mode.mica; RESTORE_TRANSPARENT=$mode.transparent; RESTORE_LEAF_EMPTY=$mode.empty}.GetEnumerator()) {
        if ($setting.Value) { [Environment]::SetEnvironmentVariable($setting.Key, '1', 'Process') }
        else { [Environment]::SetEnvironmentVariable($setting.Key, $null, 'Process') }
    }
    $capture = Start-Process -FilePath $ffmpeg -ArgumentList @('-hide_banner', '-loglevel', 'warning', '-f', 'gdigrab', '-draw_mouse', '0', '-framerate', '60', '-offset_x', '48', '-offset_y', '48', '-video_size', '640x480', '-i', 'desktop', '-t', '10', '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '18', '-pix_fmt', 'yuv420p', (Join-Path $directory 'restore.mp4')) -WindowStyle Hidden -RedirectStandardError (Join-Path $directory 'capture.log') -PassThru
    $probe = Start-Process -FilePath $binary -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardOutput (Join-Path $directory 'events.log') -RedirectStandardError (Join-Path $directory 'stderr.log') -PassThru
    $null = $probe.Handle
    if (-not $probe.WaitForExit(14000)) { Stop-Process -Id $probe.Id; throw 'Restore probe exceeded deadline.' }
    if ($probe.ExitCode -ne 0) { Get-Content (Join-Path $directory 'stderr.log'); throw 'Native probe failed.' }
    if (-not $capture.WaitForExit(14000)) { Stop-Process -Id $capture.Id; throw 'Capture exceeded deadline.' }
    Write-Output "Finished $($mode.name)"
}
