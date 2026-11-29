param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Shell through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')
. (Join-Path $PSScriptRoot 'activity-helpers.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'shell'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'
$env:GUINEA_TRACE_RENDER_MS = '0'
$mark = 'ui::layouts::metrics_pane::SidebarMark::'
$menuId = $mark + 'Charts'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_SHELL_STEP = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog

function Get-MenuRight($Window) {
    Wait-Until 'the chart menu with its final position' {
        $menu = Find-ById $Window $menuId
        if ($menu -and !$menu.Current.IsOffscreen) {
            $rect = $menu.Current.BoundingRectangle
            if (!$rect.IsEmpty -and $rect.Width -gt 0) { $rect.Right - $Window.Current.BoundingRectangle.Left }
        }
    }
}

function Get-DiskToggle($Window) {
    if (!(Find-ById $Window ($mark + 'ShowDisk'))) {
        Invoke-Element (Get-Control $Window $menuId)
    }
    (Get-Control $Window ($mark + 'ShowDisk')).GetCurrentPattern($toggle)
}

function Read-FooterText($Window) {
    $menu = Get-Control $Window $menuId
    $top = $menu.Current.BoundingRectangle.Bottom
    $labels = @{}
    foreach ($item in (Get-ActivityElementsWithNames $Window $activityTextCondition)) {
        $name = $item.Cached.Name -replace '[\u2068\u2069]', ''
        if ($name -and !$item.Current.IsOffscreen) {
            $position = $item.Current.BoundingRectangle.Top
            if ($position -ge $top) { $labels[$name] = $position }
        }
    }
    $labels
}

try {
    $edges = @{}
    foreach ($width in @(260, 500, 5000)) {
        [IO.File]::WriteAllText($step, '')
        $env:UNIPROC_NATIVE_SHELL_WIDTH = "$width"
        Test-Fixture $Executable $PidFile {
            param($window)
            $edges[$width] = Get-MenuRight $window
            if ($width -ne 5000) { return }

            [IO.File]::WriteAllText($step, 'initial')
            $null = Wait-Until 'the initial Services report' { Find-ByName $window 'Shell fixture service' }
            $labels = Wait-Until 'the five chart titles, initial rate bounds and current CPU frequency' {
                $actual = Read-FooterText $window
                foreach ($name in @('CPU', 'Memory', 'Disk', 'Network', 'GPU', '100 KB/s', '100 Kbps', '3.8 GHz')) {
                    if (!$actual.ContainsKey($name)) { return }
                }
                $actual
            }
            if ($labels.Keys -match '2\.9|/') {
                # Rate labels legitimately include /s, so check the CPU interval below.
                $cpuExtra = $labels.Keys | Where-Object {
                    $labels[$_] -ge $labels['CPU'] -and $labels[$_] -lt $labels['Memory'] -and $_ -match '2\.9|/'
                }
                if ($cpuExtra) { throw "Unexpected CPU label: $cpuExtra" }
            }
            if ($labels['3.8 GHz'] -lt $labels['CPU'] -or $labels['3.8 GHz'] -ge $labels['Memory']) {
                throw 'CPU shows its maximum frequency alongside the current reading'
            }
            if ($labels['100 KB/s'] -lt $labels['Disk'] -or $labels['100 KB/s'] -ge $labels['Network'] -or
                $labels['100 Kbps'] -lt $labels['Network'] -or $labels['100 Kbps'] -ge $labels['GPU']) {
                throw 'A rate scale label is outside its chart header'
            }

            $before = @(Read-ActionLog $traceLog).Count
            [IO.File]::WriteAllText($step, 'rates')
            $null = Wait-Until 'new sidebar rates and a sidebar tile render' {
                $actual = Read-FooterText $window
                $actual.ContainsKey('2.0 MB/s') -and $actual.ContainsKey('8.4 Mbps') -and
                    (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^render\t.*SidebarTile$')
            }
            if (@(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^render\t.*(?:\bShell|\bServices)$') {
                throw 'Rate samples redrew Shell or Services'
            }

            $diskToggle = Get-DiskToggle $window
            if ($diskToggle.Current.ToggleState.ToString() -ne 'On') { throw 'Disk is disabled initially' }
            $diskToggle.Toggle()
            $null = Wait-Until 'only Disk removed from the sidebar' {
                $actual = Read-FooterText $window
                !$actual.ContainsKey('Disk') -and $actual.ContainsKey('Network')
            }
            $diskToggle = Get-DiskToggle $window
            if ($diskToggle.Current.ToggleState.ToString() -ne 'Off') { throw 'Disk remained checked' }
            $diskToggle.Toggle()
            $null = Wait-Until 'Disk restored with its last rate' {
                $actual = Read-FooterText $window
                $actual.ContainsKey('Disk') -and $actual.ContainsKey('2.0 MB/s')
            }
        }
    }
    if ($edges[500] - $edges[260] -lt 100 -or [Math]::Abs($edges[500] - $edges[5000]) -gt 2) {
        throw "Pane width did not clamp to the rendered width at 500 DIP: $($edges | Out-String)"
    }
    Write-Output 'PASS sidebar width clamp, tiles and isolated rate updates'
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
