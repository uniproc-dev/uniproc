param(
    [string[]]$Modes=@('none','blank','live','stepped','frozen','push'),
    [int]$CadenceMs=1000,
    [string]$Output='sidebar-charts-cpu.csv',
    [string]$Executable='sidebar_charts_cpu_probe.exe'
)
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$exe=Join-Path $repo "target/debug/examples/$Executable"
$rows=@()
foreach($mode in $Modes) {
    $env:CHART_PROBE_MODE=$mode
    $env:CHART_PROBE_CADENCE_MS="$CadenceMs"
    $p=Start-Process -FilePath $exe -WorkingDirectory $repo -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $repo "target/sidebar-chart-$mode.log")
    Start-Sleep -Seconds 3
    $p.Refresh(); $before=$p.TotalProcessorTime.TotalSeconds; $clock=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 10
    $p.Refresh(); $cpu=$p.TotalProcessorTime.TotalSeconds-$before; $wall=$clock.Elapsed.TotalSeconds
    $row=[pscustomobject]@{Mode=$mode;CadenceMs=$CadenceMs;CpuSeconds=$cpu;WallSeconds=$wall;OneCorePercent=100*$cpu/$wall}
    $rows+=$row; $row | ConvertTo-Json -Compress
    if(-not $p.WaitForExit(12000)) { throw 'Chart probe did not close normally' }
}
$rows | Export-Csv -LiteralPath (Join-Path $repo "target/$Output") -NoTypeInformation
