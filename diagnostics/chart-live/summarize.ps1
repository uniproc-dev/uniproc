param([Parameter(Mandatory)][string]$Directory)
$frames = Import-Csv -LiteralPath "$Directory/frames.csv"
$frames | Group-Object phase,chart | ForEach-Object {
    $items = $_.Group
    $finish = @($items | ForEach-Object { [double]$_.finish_us } | Sort-Object)
    $wall = @($items | ForEach-Object { [double]$_.device_us + [double]$_.surface_us + [double]$_.prepare_us + [double]$_.begin_us + [double]$_.paint_us + [double]$_.finish_us + [double]$_.attach_us } | Sort-Object)
    [pscustomobject]@{
        phase = $items[0].phase
        chart = $items[0].chart
        frames = $items.Count
        stage_sum_mean_us = ($wall | Measure-Object -Average).Average
        stage_sum_p95_us = $wall[[math]::Floor($wall.Count * 0.95)]
        finish_p95_us = $finish[[math]::Floor($finish.Count * 0.95)]
    }
} | Export-Csv -LiteralPath "$Directory/stages.csv" -NoTypeInformation
$samples = @(Import-Csv -LiteralPath "$Directory/process.csv")
$deltas = for ($i=1; $i -lt $samples.Count; $i++) {
    $previous = $samples[$i-1]; $current = $samples[$i]
    $at = [double]$current.elapsed_s
    $phase = [math]::Floor($at / 12)
    $within = $at % 12
    if ($phase -lt 4 -and $within -ge 3 -and $within -le 10) {
        [pscustomobject]@{
            phase = @('pixel','smooth','paused','unmounted')[$phase]
            cpu_ms = [double]$current.cpu_ms - [double]$previous.cpu_ms
            wall_ms = 1000 * ($at - [double]$previous.elapsed_s)
        }
    }
}
$deltas | Group-Object phase | ForEach-Object {
    $cpu = ($_.Group | Measure-Object -Property cpu_ms -Sum).Sum
    $wall = ($_.Group | Measure-Object -Property wall_ms -Sum).Sum
    [pscustomobject]@{
        phase = $_.Name
        samples = $_.Count
        cpu_one_core_percent = 100 * $cpu / $wall
        cpu_machine_percent = 100 * $cpu / $wall / [int]$env:NUMBER_OF_PROCESSORS
    }
} | Export-Csv -LiteralPath "$Directory/cpu.csv" -NoTypeInformation
Get-Content -LiteralPath "$Directory/cpu.csv"
Get-Content -LiteralPath "$Directory/stages.csv"
