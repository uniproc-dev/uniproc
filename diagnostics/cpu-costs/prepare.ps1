param(
    [Parameter(Mandatory)][string]$Etl,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [int]$TargetProcess = 27752,
    [long]$FromUs = 35000000,
    [long]$ToUs = 85000000,
    [switch]$ReuseExports
)

$ErrorActionPreference = 'Stop'
$etlPath = (Resolve-Path -LiteralPath $Etl).Path
$destination = [IO.Path]::GetFullPath($OutputDirectory)
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$xperf = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/Windows Performance Toolkit/xperf.exe'
$eventsPath = Join-Path $destination 'profile-events.csv'

if (-not $ReuseExports) {
    if (Test-Path -LiteralPath $eventsPath) {
        throw 'Use another output directory or explicitly reuse the existing exports.'
    }

    & $xperf -i $etlPath -o $eventsPath -quiet -a dumper -provider '{CE1DBFB4-137E-4DA6-87B0-3F59AA102CBC}'
    if ($LASTEXITCODE -ne 0) { throw 'SampledProfile export failed.' }

    foreach ($report in @(
        @{Name='scheduled-cpu.txt'; Arguments=@('-a', 'cswitch', '-process', '-thread', '-range', "$FromUs", "$ToUs")},
        @{Name='profile-modules.txt'; Arguments=@('-a', 'profile', '-detail', '-range', "$FromUs", "$ToUs")},
        @{Name='trace-stats.txt'; Arguments=@('-a', 'tracestats')}
    )) {
        $arguments = @('-i', $etlPath, '-quiet') + $report.Arguments + @('-ao', (Join-Path $destination $report.Name))
        & $xperf @arguments
        if ($LASTEXITCODE -ne 0) { throw "Export failed: $($report.Name)" }
    }
}

$pattern = '^\s*SampledProfile,\s*(\d+),\s*[^,]*\(\s*' + $TargetProcess + '\),\s*(\d+),\s*(0x[0-9a-fA-F]+),'
$events = @(foreach ($line in [IO.File]::ReadLines($eventsPath)) {
    if ($line -notmatch $pattern) { continue }
    $timestamp = [long]$Matches[1]
    $thread = [int]$Matches[2]
    $pc = $Matches[3]
    if ($timestamp -lt $FromUs -or $timestamp -ge $ToUs) { continue }

    $fields = $line.Split(',')
    $count = [int]$fields[8].Trim()
    if ($count -ne 1) { throw 'Batched samples need explicit weighting; this query assumes Count=1.' }

    [pscustomobject]@{etw_us=$timestamp; tid=$thread; pc=$pc; count=$count}
})
if ($events.Count -eq 0) { throw 'No genuine CPU samples in the selected interval.' }

$events | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'actual-cpu-events.json')
$values = ($events | ForEach-Object { '(' + ($_.etw_us * 1000) + ',' + $_.tid + ')' }) -join ','
$prefix = @"
WITH RECURSIVE
actual(etw_ts,tid) AS (VALUES $values),
selected AS (
    SELECT ps.id,ps.callsite_id,a.tid
    FROM actual a
    JOIN thread t ON t.tid=a.tid
        AND t.upid=(SELECT upid FROM process WHERE pid=$TargetProcess LIMIT 1)
    JOIN perf_sample ps ON ps.utid=t.utid
        AND ps.ts BETWEEN a.etw_ts-1000 AND a.etw_ts+1000
),
walk(sample_id,frame_id,parent_id) AS (
    SELECT s.id,c.frame_id,c.parent_id
    FROM selected s JOIN stack_profile_callsite c ON c.id=s.callsite_id
    UNION ALL
    SELECT w.sample_id,c.frame_id,c.parent_id
    FROM walk w JOIN stack_profile_callsite c ON c.id=w.parent_id
)
"@

$flags = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'flags.sql') -Raw
$classify = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'classify.sql') -Raw).Replace('__ACTUAL_COUNT__', [string]$events.Count)
($prefix + ', ' + $flags + $classify) | Set-Content -LiteralPath (Join-Path $destination 'classification.sql')

foreach ($name in @('matching', 'inclusive')) {
    $suffix = (Get-Content -LiteralPath (Join-Path $PSScriptRoot "$name.sql") -Raw).Replace('__TARGET_PID__', [string]$TargetProcess)
    ($prefix + $suffix) | Set-Content -LiteralPath (Join-Path $destination "$name.sql")
}

[ordered]@{
    etl=$etlPath
    target_pid=$TargetProcess
    from_us=$FromUs
    to_us=$ToUs
    actual_samples=$events.Count
    sample_count_values=@($events | ForEach-Object count | Sort-Object -Unique)
    sql_input='Load the original raw.pftrace, never the causal combined trace. Run matching.sql first; reject ambiguous joins.'
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'preparation.json')

Write-Output "Prepared $($events.Count) genuine CPU events and three read-only Perfetto queries."
