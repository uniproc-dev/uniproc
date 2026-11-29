param([string]$Name = (Get-Date -Format 'yyyyMMdd-HHmmss'), [int]$Seconds = 100, [switch]$Cycles, [switch]$NoProfiler)
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$binary = Join-Path $workspace 'target/debug/uniproc.exe'
$savedBinary = Join-Path $workspace 'target/window-timing/bin/uniproc.exe'
if ((Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath $savedBinary).Hash) {
    throw 'The runnable executable no longer matches the symbolized timing build.'
}
$directory = Join-Path $workspace "target/window-timing/$Name"
if (Test-Path -LiteralPath $directory) { throw 'Use a new recording name.' }
New-Item -ItemType Directory -Path $directory | Out-Null

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class UniprocTimingClose {
    [DllImport("user32.dll", SetLastError = true)]
    public static extern bool PostMessage(IntPtr hwnd, uint message, UIntPtr wparam, IntPtr lparam);
}
'@

$env:UNIPROC_NO_DEVTOOLS = '1'
$env:UNIPROC_PROFILE_ROUTE = 'Processes'
$env:UNIPROC_WINDOW_TIMING = '1'
if ($Cycles) { $env:UNIPROC_WINDOW_TIMING_CYCLES = '1' } else { Remove-Item Env:UNIPROC_WINDOW_TIMING_CYCLES -ErrorAction SilentlyContinue }

$arguments = @('record', '--no-ui', '--rate', '100', '--output', (Join-Path $directory 'profile'), '--', $binary)
if ($NoProfiler) {
    Remove-Item Env:GUINEA_TRACE_FILE -ErrorAction SilentlyContinue
    $profiler = Start-Process -FilePath $binary -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardOutput (Join-Path $directory 'application.stdout.log') -RedirectStandardError (Join-Path $directory 'application.stderr.log') -PassThru
} else {
    $profiler = Start-Process -FilePath 'C:\Users\ignat\.cargo\bin\guinea-profile.exe' -ArgumentList $arguments -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardOutput (Join-Path $directory 'profile.stdout.log') -RedirectStandardError (Join-Path $directory 'profile.stderr.log') -PassThru
}

$deadline = [DateTime]::UtcNow.AddSeconds(30)
$target = $null
while (-not $target -and [DateTime]::UtcNow -lt $deadline) {
    $target = Get-Process -Name uniproc -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $binary } | Select-Object -First 1
    if ($profiler.HasExited) { throw 'The profiler exited before the application started. See profile.stderr.log.' }
    if (-not $target) { [Threading.Thread]::Sleep(100) }
}
if (-not $target) { throw 'The profiled application did not start.' }

$metadata = [ordered]@{
    pid = $target.Id
    process_start_utc = $target.StartTime.ToUniversalTime().ToString('o')
    logical_processors = [Environment]::ProcessorCount
    executable = $binary
    sha256 = (Get-FileHash -LiteralPath $binary).Hash
    build = 'Debug; selected application/native packages with line tables'
    cycles = $Cycles.IsPresent
    requested_seconds = $Seconds
    sampler_hz = if ($NoProfiler) { $null } else { 100 }
    profiled = -not $NoProfiler.IsPresent
}
$metadata | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $directory 'measurement.json')

$writer = [IO.StreamWriter]::new((Join-Path $directory 'cpu.csv'), $false, [Text.UTF8Encoding]::new($false))
$writer.WriteLine('utc,process_age_ms,cpu_total_ms,working_set_bytes')
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    while ($clock.Elapsed.TotalSeconds -lt $Seconds -and -not $target.HasExited) {
        $target.Refresh()
        $stamp = [DateTime]::UtcNow
        $writer.WriteLine([string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0},{1:F3},{2:F3},{3}', $stamp.ToString('o'), ($stamp - $target.StartTime.ToUniversalTime()).TotalMilliseconds, $target.TotalProcessorTime.TotalMilliseconds, $target.WorkingSet64))
        [Threading.Thread]::Sleep(100)
    }
} finally {
    $writer.Dispose()
}

$target.Refresh()
if (-not $target.HasExited) {
    if ($NoProfiler) {
        Stop-Process -Id $target.Id
    } else {
        $window = $target.MainWindowHandle
        if ($window -eq [IntPtr]::Zero) { throw 'No main window to close gracefully; the recording remains active.' }
        if (-not [UniprocTimingClose]::PostMessage($window, 0x10, [UIntPtr]::Zero, [IntPtr]::Zero)) {
            throw 'Closing the profiled window failed.'
        }
        if (-not $target.WaitForExit(10000)) {
            throw 'A retained panel kept the application alive; the recording remains active. Do not send WM_QUIT: it caused a shutdown crash in the first measurement.'
        }
    }
}

$target.WaitForExit()
Copy-Item -LiteralPath (Join-Path $workspace 'run_desktop.log') -Destination (Join-Path $directory 'application.jsonl')
$profiler.WaitForExit()
if (-not $NoProfiler -and $profiler.ExitCode -ne 0) { throw "Profiling failed with exit code $($profiler.ExitCode); original inputs are retained." }
Write-Output "Completed recording: $directory"
