param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference = 'Stop'
$directory = [IO.Path]::GetFullPath($Directory)
$metadata = Get-Content -LiteralPath (Join-Path $directory 'measurement.json') -Raw | ConvertFrom-Json
$events = @(Get-Content -LiteralPath (Join-Path $directory 'application.jsonl') | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object target -eq 'uniproc::window_timing')
$stderr = if ($metadata.profiled -eq $false) { 'application.stderr.log' } else { 'profile.stderr.log' }
$lines = Get-Content -LiteralPath (Join-Path $directory $stderr)
$native = @($lines | ForEach-Object {
    if ($_ -match '^UNIPROC_PANEL_TIMING stage=(\S+) epoch_us=(\d+) hwnd=(\d+) generation=(\d+)\s*(.*)$') {
        [pscustomobject]@{stage=$Matches[1]; epoch_us=[double]$Matches[2]; hwnd=$Matches[3]; generation=[int]$Matches[4]; detail=$Matches[5]}
    }
})

$origin = $null
foreach ($line in $lines) {
    if ($line -match '^(\S+)\s+INFO uniproc::window_timing:.*stage="logging_ready" elapsed_us=(\d+)') {
        $origin = ([DateTimeOffset]::Parse($Matches[1]).UtcTicks - [DateTimeOffset]::UnixEpoch.UtcTicks) / 10.0 - [double]$Matches[2]
        break
    }
}
if ($null -eq $origin) { throw 'Missing the main-entry time anchor.' }

$requests = @($events | Where-Object stage -eq 'compact_probe_dispatched')
$openings = @()
for ($index = 0; $index -lt $requests.Count; $index += 2) {
    $request = $requests[$index]
    $begin = $origin + $request.elapsed_us
    $end = if ($index + 1 -lt $requests.Count) { $origin + $requests[$index+1].elapsed_us } else { [double]::PositiveInfinity }
    $stages = @($native | Where-Object { $_.epoch_us -ge $begin -and $_.epoch_us -lt $end })
    $shown = $stages | Where-Object stage -eq 'native_shown' | Select-Object -First 1
    $started = $stages | Where-Object { $_.stage -eq 'animation_started' -and $_.detail -eq 'true' } | Select-Object -First 1
    $finished = $stages | Where-Object { $_.stage -eq 'animation_finished_message' -and $_.detail -eq 'true' } | Select-Object -First 1
    $rendered = $events | Where-Object { $_.stage -eq 'compact_table_xaml_rendered' -and $_.request -eq $request.request } | Select-Object -First 1
    $openings += [pscustomobject]@{
        request=$request.request
        native_show_ms=if ($shown) { [math]::Round(($shown.epoch_us-$begin)/1000,3) } else { $null }
        table_xaml_ms=if ($rendered) { [math]::Round(($rendered.elapsed_us-$request.elapsed_us)/1000,3) } else { $null }
        animation_finished_ms=if ($finished) { [math]::Round(($finished.epoch_us-$begin)/1000,3) } else { $null }
        animation_ms=if ($started -and $finished) { [math]::Round(($finished.epoch_us-$started.epoch_us)/1000,3) } else { $null }
    }
}

$samples = @(Import-Csv -LiteralPath (Join-Path $directory 'cpu.csv') | ForEach-Object {
    [pscustomobject]@{utc=$_.utc; age=[double]::Parse($_.process_age_ms,[Globalization.CultureInfo]::InvariantCulture); cpu=[double]::Parse($_.cpu_total_ms,[Globalization.CultureInfo]::InvariantCulture)}
})
$windows = @()
$left = 0
for ($right = 1; $right -lt $samples.Count; $right++) {
    while ($left + 1 -lt $right -and $samples[$right].age-$samples[$left+1].age -ge 1000) { $left++ }
    $duration = $samples[$right].age-$samples[$left].age
    if ($samples[$left].age -ge 35000 -and $duration -ge 1000) {
        $windows += [pscustomobject]@{utc=$samples[$right].utc; percent=100*($samples[$right].cpu-$samples[$left].cpu)/$duration/$metadata.logical_processors}
    }
}
$idle = @($samples | Where-Object age -ge 35000)
$average = if ($idle.Count -gt 1) { 100*($idle[-1].cpu-$idle[0].cpu)/($idle[-1].age-$idle[0].age)/$metadata.logical_processors } else { $null }
$startStamp = if ($metadata.process_start_utc -is [DateTime]) { [DateTimeOffset]$metadata.process_start_utc } else { [DateTimeOffset]::Parse($metadata.process_start_utc) }
$processStart = ($startStamp.UtcTicks-[DateTimeOffset]::UnixEpoch.UtcTicks)/10.0
$main = $events | Where-Object stage -eq 'main_xaml_rendered' | Select-Object -First 1
$report = [ordered]@{
    metadata=$metadata
    loader_to_main_ms=[math]::Round(($origin-$processStart)/1000,3)
    startup=@($events | Where-Object request -eq 0 | Select-Object stage,elapsed_us)
    process_to_main_xaml_ms=if ($main) { [math]::Round(($origin-$processStart+$main.elapsed_us)/1000,3) } else { $null }
    openings=$openings
    idle_average_cpu_percent=$average
    idle_top_1s_windows=@($windows | Sort-Object percent -Descending | Select-Object -First 5)
    caveats=@('Rendered is a XAML callback, not physical DWM presentation or completed icon decoding.', 'Opening commands are diagnostic application callbacks, not keyboard input.', 'Missing XAML callbacks remain null.', 'CPU percentages use process CPU counters and actual wall time, divided by logical processor count.')
}
$report | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $directory 'summary.json')
$report | ConvertTo-Json -Depth 8
