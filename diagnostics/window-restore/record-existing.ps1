param([int]$TargetPid, [long]$WindowHandle, [string]$OutputDirectory, [ValidateSet('gdi', 'dxgi')][string]$CaptureMode = 'gdi')
$ErrorActionPreference = 'Stop'
$target = Get-Process -Id $TargetPid
if ($target.ProcessName -ne 'uniproc') { throw 'The target must be Uniproc.' }
if ($target.Path -and $target.Path -ne 'D:\projects\uniproc\target\debug\uniproc.exe') { throw 'The target must be the current Debug Uniproc.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RestoreRecording {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rectangle);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
}
'@
$window = [IntPtr]::new($WindowHandle)
$owner = [uint32]0
[void][RestoreRecording]::GetWindowThreadProcessId($window, [ref]$owner)
if ($owner -ne $TargetPid) { throw 'Window ownership changed.' }
if ([RestoreRecording]::IsIconic($window)) {
    if (-not [RestoreRecording]::ShowWindowAsync($window, 4)) { throw 'Initial restore was rejected.' }
    [Threading.Thread]::Sleep(1200)
}
$rectangle = [RestoreRecording+Rect]::new()
if (-not [RestoreRecording]::GetWindowRect($window, [ref]$rectangle)) { throw 'Cannot read the window rectangle.' }
$width = $rectangle.Right - $rectangle.Left
$height = $rectangle.Bottom - $rectangle.Top
if ($width -lt 300 -or $height -lt 300 -or $rectangle.Left -lt 0 -or $rectangle.Top -lt 0) { throw 'Restore the normal window before recording.' }
$ffmpeg = 'C:\Users\ignat\AppData\Local\Microsoft\WinGet\Links\ffmpeg.exe'
$inputArguments = if ($CaptureMode -eq 'dxgi') {
    @('-f', 'lavfi', '-i', "ddagrab=output_idx=0:framerate=60:draw_mouse=0:video_size=${width}x${height}:offset_x=$($rectangle.Left):offset_y=$($rectangle.Top)", '-vf', 'hwdownload,format=bgra')
} else {
    @('-f', 'gdigrab', '-draw_mouse', '0', '-framerate', '60', '-offset_x', $rectangle.Left, '-offset_y', $rectangle.Top, '-video_size', "${width}x${height}", '-i', 'desktop')
}
@{capture=$CaptureMode;left=$rectangle.Left;top=$rectangle.Top;width=$width;height=$height} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'capture.json')
$capture = Start-Process -FilePath $ffmpeg -ArgumentList (@('-hide_banner', '-loglevel', 'warning') + $inputArguments + @('-t', '9', '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '18', '-pix_fmt', 'yuv420p', (Join-Path $OutputDirectory 'restore.mp4'))) -WindowStyle Hidden -RedirectStandardError (Join-Path $OutputDirectory 'capture.log') -PassThru
$clock = [Diagnostics.Stopwatch]::StartNew()
$events = @()
try {
    [Threading.Thread]::Sleep(1200)
    for ($cycle = 0; $cycle -lt 3; $cycle++) {
        $events += [pscustomobject]@{stage='minimize';cycle=$cycle;elapsed_ms=$clock.Elapsed.TotalMilliseconds}
        if (-not [RestoreRecording]::ShowWindowAsync($window, 7)) { throw 'Minimize was rejected.' }
        [Threading.Thread]::Sleep(700)
        $events += [pscustomobject]@{stage='restore';cycle=$cycle;elapsed_ms=$clock.Elapsed.TotalMilliseconds}
        if (-not [RestoreRecording]::ShowWindowAsync($window, 4)) { throw 'Restore was rejected.' }
        [Threading.Thread]::Sleep(1400)
    }
} finally {
    [void][RestoreRecording]::ShowWindowAsync($window, 4)
    $events | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'events.json')
}
if (-not $capture.WaitForExit(15000)) { Stop-Process -Id $capture.Id; throw 'Capture exceeded its deadline.' }
$capture.Refresh()
if ($null -ne $capture.ExitCode -and $capture.ExitCode -ne 0) { throw 'Screen capture failed.' }
