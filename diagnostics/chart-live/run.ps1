param([string]$Output = "D:/projects/uniproc/target/chart-native-run")
$ErrorActionPreference = 'Stop'
$directory = [IO.Path]::GetFullPath($Output)
New-Item -ItemType Directory -Force -Path $directory | Out-Null
$env:CHART_PROBE_OUTPUT = $directory
$exe = 'D:/projects/uniproc/target/chart-native-build/debug/chart-native-probe.exe'
$probe = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -RedirectStandardOutput "$directory/stdout.log" -RedirectStandardError "$directory/stderr.log"
$rows = [Collections.Generic.List[object]]::new()
while (-not $probe.HasExited) {
    $probe.Refresh()
    if ($probe.HasExited) { break }
    $rows.Add([pscustomobject]@{
        elapsed_s = ([datetime]::Now - $probe.StartTime).TotalSeconds
        cpu_ms = $probe.TotalProcessorTime.TotalMilliseconds
        private_bytes = $probe.PrivateMemorySize64
        working_set_bytes = $probe.WorkingSet64
    })
    Start-Sleep -Milliseconds 1000
}
$rows | Export-Csv -LiteralPath "$directory/process.csv" -NoTypeInformation
if ($probe.ExitCode -ne 0) { throw "Probe exit: $($probe.ExitCode)" }
Get-Content -LiteralPath "$directory/summary.csv"
