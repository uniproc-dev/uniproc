param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [int]$Seconds = 45,
    [int]$WarmupSeconds = 15
)

$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$binary = Join-Path $workspace 'target/debug/uniproc.exe'
$destination = [IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $destination) { throw 'Use a new output directory.' }
if (Get-Process -Name uniproc -ErrorAction SilentlyContinue | Where-Object { $_.Threads.Count -gt 0 }) { throw 'An application is already running.' }
New-Item -ItemType Directory -Path $destination | Out-Null

$environment = @{
    UNIPROC_NO_DEVTOOLS='1'
    UNIPROC_PROFILE_ROUTE='Processes'
    UNIPROC_WINDOW_TIMING='1'
    UNIPROC_WINDOW_TIMING_CYCLES=$null
    GUINEA_TRACE_FILE=$null
    UNIPROC_PROCESSES_PREVIEW=$null
}
$previous = @{}
foreach ($name in $environment.Keys) {
    $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
    [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process')
}

$application = $null
try {
    $application = Start-Process -FilePath $binary -WorkingDirectory $workspace -WindowStyle Hidden -RedirectStandardError (Join-Path $destination 'stderr.log') -RedirectStandardOutput (Join-Path $destination 'stdout.log') -PassThru
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $samples = [Collections.Generic.List[object]]::new()

    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        $application.Refresh()
        if ($application.HasExited) { throw "Application exited: $($application.ExitCode)" }
        $before = $clock.Elapsed.TotalMilliseconds
        $cpu = $application.TotalProcessorTime.TotalMilliseconds
        $after = $clock.Elapsed.TotalMilliseconds
        $samples.Add([pscustomobject]@{wall_ms=($before+$after)/2; cpu_ms=$cpu})
        [Threading.Thread]::Sleep(100)
    }

    $samples | Export-Csv -LiteralPath (Join-Path $destination 'cpu.csv') -NoTypeInformation
    $idle = @($samples | Where-Object wall_ms -ge ($WarmupSeconds*1000))
    if ($idle.Count -lt 2) { throw 'No idle interval was measured.' }
    $processors = [Environment]::ProcessorCount
    $duration = $idle[-1].wall_ms-$idle[0].wall_ms
    $cpu = $idle[-1].cpu_ms-$idle[0].cpu_ms

    [ordered]@{
        pid=$application.Id
        sha256=(Get-FileHash -LiteralPath $binary).Hash
        logical_processors=$processors
        measured_wall_ms=$duration
        measured_cpu_ms=$cpu
        machine_cpu_percent=100*$cpu/$duration/$processors
        warmup_seconds=$WarmupSeconds
        route='Processes'
        profiler=$false
        caveat='Sequential live-system runs; real reports and surrounding load can differ. Process CPU counters, not sampled function costs.'
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'summary.json')
} finally {
    if ($application) {
        $application.Refresh()
        if (-not $application.HasExited) {
            if ($application.Path -ne $binary) { throw 'Refusing to stop a process whose executable changed.' }
            Stop-Process -Id $application.Id
            $application.WaitForExit()
        }
    }
    foreach ($name in $previous.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
}

Get-Content -LiteralPath (Join-Path $destination 'summary.json')
