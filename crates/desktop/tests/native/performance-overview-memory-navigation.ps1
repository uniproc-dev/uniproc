param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
if (!$PidFile -or !$env:GUINEA_UIA_HELPERS) { throw 'Use the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'navigation.ps1')

$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Performance'
$step = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = $step
$prefix = 'ui::pages::performance::marks::PerformanceMark::'
$degree = [char]0x00B0
$dot = [char]0x00B7
$cpuTemperature = "51.5 ${degree}C"
$cpuResourceReadout = "$cpuTemperature $dot 3.2 GHz"
$memoryResourceReadout = "5.0 GB / 8.0 GB $dot 41.5 ${degree}C"

function Wait-Readout($Root, [string[]]$Present, [string[]]$Absent = @()) {
    $null = Wait-Until "readouts [$($Present -join ', ')] without [$($Absent -join ', ')]" {
        $cache = [System.Windows.Automation.CacheRequest]::new()
        $cache.Add([System.Windows.Automation.AutomationElement]::NameProperty)
        $active = $cache.Activate()
        try {
            $elements = $Root.FindAll([System.Windows.Automation.TreeScope]::Descendants,
                [System.Windows.Automation.Condition]::TrueCondition)
            $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
            foreach ($element in $elements) {
                $null = $names.Add(($element.Cached.Name -replace '[\u2068\u2069]', ''))
            }
            @($Present | Where-Object { !$names.Contains($_) }).Count -eq 0 -and
                @($Absent | Where-Object { $names.Contains($_) }).Count -eq 0
        } finally {
            $active.Dispose()
        }
    }
}

function Get-Resource($Window, [string]$Name) {
    Wait-Until "the $Name resource button" { Find-ById $Window "$prefix${Name}Resource" }
}

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        Wait-Readout $window @('Waiting for the service')
        [IO.File]::WriteAllText($step, 'base')
        Wait-Readout $window @('Utilization', 'Fixture processor model', '3.20 GHz', $cpuTemperature)
        Wait-Readout (Get-Resource $window 'Cpu') @('25.0%', $cpuResourceReadout) @('100%')

        Invoke-Element (Get-Resource $window 'Memory')
        Wait-Readout $window @(
            'In use', 'Memory usage', '8.0 GB', '5.0 GB', '9.0 GB / 16.0 GB', 'Memory composition'
        ) @('Utilization', 'Private working set')
        Wait-Readout (Get-Resource $window 'Memory') @('62.5%', '5.0 GB / 8.0 GB') @('100%', $cpuTemperature)

        [IO.File]::WriteAllText($step, 'memory')
        Wait-Readout $window @(
            'In use (Compressed)', '5.0 GB (0 B)', 'Cached', 'Paged pool', 'Non-paged pool',
            '9.0 GB DDR4', '2666 MT/s', '1 of 2', 'SODIMM', 'Hardware reserved', 'Modified', 'Standby', 'Free',
            'Memory composition'
        )
        Wait-Readout (Get-Resource $window 'Memory') @($memoryResourceReadout)

        Select-Navigation $window 'Settings'
        $setting = Wait-Until 'the temperature values switch' {
            Find-ById $window 'ui::pages::settings::marks::SettingsMark::TemperatureValues'
        }
        $toggle = $setting.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        if ($toggle.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::Off) {
            $toggle.Toggle()
        }
        $null = Wait-Until 'temperature values enabled' {
            $toggle.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On
        }

        [IO.File]::WriteAllText($step, 'navigation')
        Wait-Readout $window @('66.0%') @('Memory composition', 'Utilization')
        Select-Navigation $window 'Performance'
        Wait-Readout $window @('Memory usage', 'In use', 'Memory composition') @('In use (Compressed)')

        Invoke-Element (Get-Resource $window 'Cpu')
        Wait-Readout $window @('Utilization', '3.20 GHz', $cpuTemperature) @("48.0 ${degree}C")
        Wait-Readout (Get-Resource $window 'Cpu') @('66.0%')

        [IO.File]::WriteAllText($step, 'disconnect')
        Wait-Readout $window @('Waiting for the service') @(
            '3.20 GHz', $cpuTemperature, $cpuResourceReadout, $memoryResourceReadout
        )
        [IO.File]::WriteAllText($step, 'reconnect')
        Wait-Readout $window @('Utilization', 'Fixture processor model') @('Waiting for the service')
        Wait-Readout (Get-Resource $window 'Cpu') @('45.0%')
    }
    Write-Output 'PASS native Memory overview, route retention, and fresh CPU readouts after reconnection'
} finally {
    Remove-Item -LiteralPath $step
}
