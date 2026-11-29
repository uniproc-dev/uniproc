param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile, [switch]$OverviewOnly)

$ErrorActionPreference = 'Stop'
if (!$PidFile) { throw 'Launch Performance through the private desktop runner' }
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'performance'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Performance'
$env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE = [IO.Path]::GetTempFileName()

$mark = 'ui::pages::performance::marks::PerformanceMark::'
$degree = [char]0x00B0
$dot = [char]0x00B7

function Get-PerformanceElement($Window, [string]$Name) {
    Wait-Until "the Performance $Name element" { Find-ById $Window "$mark$Name" }
}

function Select-Item($Element) {
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
    $pattern.Select()
}

function Select-Navigation($Window, [string]$Name) {
    Select-Item (Wait-Until "$Name navigation item" {
        Find-ById $Window "ui::layouts::shell::ShellNav::$Name"
    })
}

function Read-Names($Root) {
    $name = [System.Windows.Automation.AutomationElement]::NameProperty
    $cache = [System.Windows.Automation.CacheRequest]::new()
    $cache.Add($name)
    $active = $cache.Activate()
    try {
        $elements = $Root.FindAll([System.Windows.Automation.TreeScope]::Descendants,
            [System.Windows.Automation.Condition]::TrueCondition)
        $names = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
        foreach ($element in $elements) {
            $null = $names.Add(($element.Cached.Name -replace '[\u2068\u2069]', ''))
        }
        return ,$names
    } finally {
        $active.Dispose()
    }
}

function Wait-Names($Root, [string[]]$Present, [string[]]$Absent = @()) {
    $null = Wait-Until "names [$($Present -join ', ')] and absence of [$($Absent -join ', ')]" {
        $names = Read-Names $Root
        @($Present | Where-Object { !$names.Contains($_) }).Count -eq 0 -and
            @($Absent | Where-Object { $names.Contains($_) }).Count -eq 0
    }
}

function Send-ReportStep([string]$Step) {
    [IO.File]::WriteAllText($env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE, $Step)
}

function Find-VerticalScroller($Element) {
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $scroll = [System.Windows.Automation.ScrollPattern]::Pattern
    for ($node = $Element; $node; $node = $walker.GetParent($node)) {
        [object]$pattern = $null
        if ($node.TryGetCurrentPattern($scroll, [ref]$pattern) -and $pattern.Current.VerticallyScrollable) {
            return $node
        }
    }
}

try {
    Test-Fixture $Executable $PidFile {
        param($window)

        Wait-Names $window @('Waiting for the service')
        $expander = Get-PerformanceElement $window 'DiskCategory'
        $expand = $expander.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern)
        if ($expand.Current.ExpandCollapseState -ne [System.Windows.Automation.ExpandCollapseState]::Expanded) {
            throw 'Disks did not start expanded'
        }
        $null = Get-PerformanceElement $window 'DiskResource'

        Send-ReportStep 'base'
        Wait-Names $window @('Utilization', 'Fixture processor model', '3.20 GHz', "51.5 ${degree}C") `
            @('Core 1', 'Core 2', "t$degree avg", "t$degree max", "30.0 ${degree}C", "62.5 ${degree}C", "95.0 ${degree}C", "48.0 ${degree}C")
        $cpu = Get-PerformanceElement $window 'CpuResource'
        Wait-Names $cpu @('25.0%', "51.5 ${degree}C $dot 3.2 GHz") @('100%')

        Send-ReportStep 'inventory'
        Wait-Names $window @('359', '6519', '162175', '12:03:04:05', '4.01 GHz', '2.90 GHz', '1', '6', '12', 'Enabled') @('4.30 GHz')
        Send-ReportStep 'hypervisor'
        Wait-Names $window @('0', '0:00:00:00', 'Enabled') @('Disabled', '2.90 GHz')
        Send-ReportStep 'disabled'
        Wait-Names $window @('Disabled') @('Enabled')
        Send-ReportStep 'base'
        Wait-Names $window @('Utilization') @('0:00:00:00', 'Disabled', 'Hypervisor present')

        if ($OverviewOnly) {
            Write-Output 'PASS Performance overview inventory, temperature and disk category'
            return
        }

        foreach ($tab in @('OverviewTab', 'ProcessesTab', 'DetailsTab')) {
            $item = Get-PerformanceElement $window $tab
            if ($item.Current.ClassName -notmatch '(^|\.)SelectorBarItem$') {
                throw "Expected a native SelectorBarItem for $tab, found $($item.Current.ClassName)"
            }
        }
        Select-Item (Get-PerformanceElement $window 'ProcessesTab')
        Wait-Names $window @('Peak', 'memory-example-0.exe') @('Utilization', 'CPU sampling')
        Invoke-Element (Get-PerformanceElement $window 'MemoryResource')
        Wait-Names $window @('In use', 'Memory usage') @('Peak', 'Private working set')
        Invoke-Element (Get-PerformanceElement $window 'CpuResource')
        Wait-Names $window @('Peak', 'memory-example-0.exe') @('Utilization')

        Select-Item (Get-PerformanceElement $window 'DetailsTab')
        Wait-Names $window @('Temperature', "51.5 ${degree}C", 'Power', 'No power readings available') `
            @('CPU Core #1', 'Vendor', 'Utilization', 'Peak')
        Send-ReportStep 'power'
        Wait-Names $window @('45.5 W') @('No power readings available')
        Send-ReportStep 'zero-power'
        Wait-Names $window @('0.0 W') @('45.5 W', 'No power readings available')
        Send-ReportStep 'unavailable'
        Wait-Names $window @('No temperature readings available', 'No power readings available') `
            @("48.0 ${degree}C", "51.5 ${degree}C", '45.5 W', '0.0 W')

        Invoke-Element (Get-PerformanceElement $window 'MemoryResource')
        Wait-Names $window @('In use', 'Memory usage', '8.0 GB', '5.0 GB', '9.0 GB / 16.0 GB', 'Memory composition') `
            @('No temperature readings available')
        if (Find-ById $window "${mark}DetailsTab") { throw 'Memory exposed the CPU Details tab' }
        $memory = Get-PerformanceElement $window 'MemoryResource'
        Wait-Names $memory @('62.5%', '5.0 GB / 8.0 GB') @('100%', "51.5 ${degree}C")

        Select-Item (Get-PerformanceElement $window 'ProcessesTab')
        Wait-Names $window @('Private working set', '% of RAM', 'memory-example-0.exe') @('Memory composition')
        $first = Find-ByName $window 'memory-example-0.exe'
        $scroll = Find-VerticalScroller $first
        if ($scroll) { Scroll-Vertically $scroll 100 }
        Wait-Names $window @('Other processes (1)', '3.1%', 'Other memory') @('memory-example-4.exe')
        Invoke-Element (Get-PerformanceElement $window 'MemoryOtherProcesses')
        if ($scroll) { Scroll-Vertically $scroll 100 }
        Wait-Names $window @('memory-example-4.exe', 'Other memory')

        Select-Item (Get-PerformanceElement $window 'OverviewTab')
        Wait-Names $window @('In use', 'Memory composition') @('Private working set')
        Send-ReportStep 'memory'
        Wait-Names $window @('In use (Compressed)', '5.0 GB (0 B)', 'Cached', 'Paged pool', 'Non-paged pool',
            '9.0 GB DDR4', '2666 MT/s', '1 of 2', 'SODIMM', 'Hardware reserved', 'Modified', 'Standby', 'Free', '35.0%')
        Wait-Names (Get-PerformanceElement $window 'MemoryResource') @("5.0 GB / 8.0 GB $dot 41.5 ${degree}C")

        Select-Navigation $window 'Settings'
        $temperatureSwitch = Wait-Until 'the temperature values switch' {
            Find-ById $window 'ui::pages::settings::marks::SettingsMark::TemperatureValues'
        }
        $toggle = $temperatureSwitch.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        $toggle.Toggle()
        $null = Wait-Until 'temperature values are enabled' {
            $toggle.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On
        }
        Send-ReportStep 'navigation'
        Wait-Names $window @('66.0%') @('Memory composition', 'Utilization')
        Select-Navigation $window 'Performance'
        Wait-Names $window @('Memory usage', 'In use', 'Memory composition')
        Invoke-Element (Get-PerformanceElement $window 'CpuResource')
        Select-Item (Get-PerformanceElement $window 'OverviewTab')
        Wait-Names $window @('Utilization', '66.0%', '3.20 GHz', "51.5 ${degree}C") @("48.0 ${degree}C")

        Send-ReportStep 'disconnect'
        Wait-Names $window @('Waiting for the service') @('3.20 GHz', "51.5 ${degree}C $dot 3.2 GHz", "51.5 ${degree}C")
        Send-ReportStep 'reconnect'
        Wait-Names $window @('Utilization', '45.0%') @('Waiting for the service')
        Write-Output 'PASS Performance reports, native resource and section selection, memory rows, and navigation'
    }
} finally {
    Remove-Item -LiteralPath $env:UNIPROC_NATIVE_PERFORMANCE_STEP_FILE
}
