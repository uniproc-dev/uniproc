param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [string]$PidFile,
    [ValidateSet('catalog', 'launches', 'favourites', 'missing-pin')][string]$Case = 'catalog'
)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'action-log.ps1')

$mark = 'ui::pages::system::marks::SystemMark'
$tools = [ordered]@{
    task_manager = 'Task Manager'
    resource_monitor = 'Resource Monitor'
    performance_monitor = 'Performance Monitor'
    reliability_monitor = 'Reliability Monitor'
    system_information = 'System Information'
    directx_diagnostic = 'DirectX Diagnostic Tool'
    event_viewer = 'Event Viewer'
    services = 'Services'
    task_scheduler = 'Task Scheduler'
    device_manager = 'Device Manager'
    disk_management = 'Disk Management'
    computer_management = 'Computer Management'
    registry_editor = 'Registry Editor'
    system_properties = 'Advanced system settings'
    environment_variables = 'Environment variables'
    startup_apps = 'Startup apps'
    installed_apps = 'Installed apps'
    storage = 'Storage'
    power = 'Power'
    windows_update = 'Windows Update'
    about = 'About'
    process_explorer = 'Process Explorer'
    process_monitor = 'Process Monitor'
    autoruns = 'Autoruns'
    tcp_view = 'TCPView'
    ram_map = 'RAMMap'
    vm_map = 'VMMap'
}
$titleProperty = [System.Windows.Automation.AutomationElement]::NameProperty
$walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
$descendants = [System.Windows.Automation.TreeScope]::Descendants
$openId = "${mark}::Open"
$openCondition = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $openId)
$titlesToTools = @{}
$toolTitleConditions = @{}
foreach ($tool in $tools.Keys) {
    $titlesToTools[$tools[$tool]] = $tool
    $toolTitleConditions[$tool] = [System.Windows.Automation.PropertyCondition]::new($titleProperty, $tools[$tool])
}

$cardCache = [System.Windows.Automation.CacheRequest]::new()
$cardCache.TreeScope = [System.Windows.Automation.TreeScope]::Element -bor [System.Windows.Automation.TreeScope]::Children
$cardCache.TreeFilter = [System.Windows.Automation.Automation]::RawViewCondition
$cardCache.Add($titleProperty)

function Get-ToolOrder($Window) {
    # A single request fetches the Open buttons and their direct raw children, including each title.
    $activeCache = $cardCache.Activate()
    try {
        $cards = $Window.FindAll($descendants, $openCondition)
    } finally {
        $activeCache.Dispose()
    }
    foreach ($card in $cards) {
        foreach ($child in $card.CachedChildren) {
            $title = $child.Cached.Name
            if ($title -and $titlesToTools.ContainsKey($title)) {
                $titlesToTools[$title]
                break
            }
        }
    }
}

function Find-ToolControl($Window, [string]$Tool, [string]$Control) {
    foreach ($element in $Window.FindAll($descendants, $toolTitleConditions[$Tool])) {
        $card = $walker.GetParent($element)
        if ($card -and $card.Current.AutomationId -eq $openId) {
            if ($Control -eq 'Open') { return $card }
            return Find-ById $card "${mark}::$Control"
        }
    }
}

function Invoke-ToolControl($Window, [string]$Tool, [string]$Control) {
    Invoke-Element (Wait-Until "$Tool $Control" { Find-ToolControl $Window $Tool $Control })
}

function Open-Catalog($Window) {
    Invoke-Element (Wait-Until 'the Tools card' { Find-ById $Window "${mark}::Tools" })
    $null = Wait-Until 'the Tools breadcrumb' { Find-ById $Window "${mark}::Back" }
}

function Return-FromCatalog($Window) {
    Invoke-Element (Wait-Until 'the Tools breadcrumb' { Find-ById $Window "${mark}::Back" })
    $null = Wait-Until 'return to the System overview' { Find-ById $Window "${mark}::Tools" }
}

function Wait-Favourites($Window, [string[]]$Expected) {
    try {
        $null = Wait-Until "the ordered favourites [$($Expected -join ', ')]" {
            ((Get-ToolOrder $Window) -join ',') -ceq ($Expected -join ',')
        }
    } catch {
        $actual = (Get-ToolOrder $Window) -join ', '
        throw "$($_.Exception.Message). Visible card order: [$actual]"
    }
}

function Wait-Catalog($Window) {
    try {
        $null = Wait-Until 'all catalog cards' {
            $observed = @(Get-ToolOrder $Window)
            @($tools.Keys | Where-Object { $_ -notin $observed }).Count -eq 0
        }
    } catch {
        $observed = @(Get-ToolOrder $Window)
        $missing = @($tools.Keys | Where-Object { $_ -notin $observed })
        throw "$($_.Exception.Message). Missing catalog cards: [$($missing -join ', ')]"
    }
}

function Write-SystemStage([string]$Stage) {
    Write-Output ('System +{0:N1}s: {1}' -f $scenarioClock.Elapsed.TotalSeconds, $Stage)
}

function Invoke-OpenTool($Window, [string]$Tool, [string]$File, [string]$Arguments = '') {
    Write-SystemStage "invoking $Tool and checking its fake launch"
    $expected = "launch`t$File`t$Arguments"
    $index = @(Read-ActionLog $actionLog).Count
    Invoke-ToolControl $Window $Tool 'Open'
    $null = Wait-Until "the fake launch for $Tool" { @(Read-ActionLog $actionLog).Count -gt $index }
    $lines = @(Read-ActionLog $actionLog)
    if ($lines.Count -ne ($index + 1) -or $lines[$index] -cne $expected) {
        throw "Unexpected fake launch for ${Tool}: $($lines[$index])"
    }
}

$actionLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'system'
$env:UNIPROC_NATIVE_UI_ROUTE = 'System'
$env:UNIPROC_NATIVE_UI_LOG = $actionLog
$env:UNIPROC_NATIVE_UI_SYSTEM_SEED_PIN = if ($Case -eq 'missing-pin') { 'autoruns' }
$scenarioClock = [Diagnostics.Stopwatch]::StartNew()
try {
    Test-Fixture $Executable $PidFile {
        param($window)

        if ($Case -eq 'missing-pin') {
            Wait-Favourites $window @('autoruns')
            Invoke-ToolControl $window 'autoruns' 'Pin'
            $null = Wait-Until 'no favourites after unpinning missing Autoruns' { Find-ById $window "${mark}::NoFavourites" }
            return
        }

        if ($Case -eq 'catalog') {
            Write-SystemStage 'checking the empty overview and opening the catalog'
            $null = Wait-Until 'empty System favourites' { Find-ById $window "${mark}::NoFavourites" }
            Open-Catalog $window
            Write-SystemStage 'checking all 27 catalog cards'
            Wait-Catalog $window
            Write-SystemStage 'checking the available and missing Sysinternals controls'
            $null = Wait-Until 'found Process Explorer has a pin and missing Process Monitor has none' {
                (Find-ToolControl $window 'process_explorer' 'Pin') -and
                    !(Find-ToolControl $window 'process_monitor' 'Pin')
            }
            if (Find-ById $window "${mark}::Forget") { throw 'The catalog offers to forget a tool' }

            Write-SystemStage 'pinning and unpinning Device Manager'
            Invoke-ToolControl $window 'device_manager' 'Pin'
            Return-FromCatalog $window
            Wait-Favourites $window @('device_manager')
            Invoke-ToolControl $window 'device_manager' 'Pin'
            $null = Wait-Until 'no favourites after unpinning Device Manager' { Find-ById $window "${mark}::NoFavourites" }
            return
        }

        if ($Case -eq 'launches') {
            Open-Catalog $window
            Invoke-OpenTool $window 'process_explorer' 'C:\Tools\procexp64.exe'
            Invoke-OpenTool $window 'process_monitor' 'https://learn.microsoft.com/sysinternals/downloads/procmon'
            Invoke-OpenTool $window 'reliability_monitor' 'perfmon.exe' '/rel'
            Invoke-OpenTool $window 'environment_variables' 'rundll32.exe' 'sysdm.cpl,EditEnvironmentVariables'
            Invoke-OpenTool $window 'startup_apps' 'ms-settings:startupapps'
            Return-FromCatalog $window
            Write-SystemStage 'checking that the download did not enter favourites'
            foreach ($tool in @('process_explorer', 'reliability_monitor', 'environment_variables', 'startup_apps')) {
                Invoke-ToolControl $window $tool 'Forget'
            }
            $null = Wait-Until 'the download did not create a favourite' { Find-ById $window "${mark}::NoFavourites" }
            return
        }

        Open-Catalog $window
        Invoke-OpenTool $window 'event_viewer' 'eventvwr.msc'
        Invoke-OpenTool $window 'registry_editor' 'regedit.exe'
        Invoke-OpenTool $window 'event_viewer' 'eventvwr.msc'
        Invoke-ToolControl $window 'process_explorer' 'Pin'
        Return-FromCatalog $window
        Write-SystemStage 'checking favourites ranking before and after unpinning'
        Wait-Favourites $window @('process_explorer', 'event_viewer', 'registry_editor')
        Invoke-ToolControl $window 'process_explorer' 'Pin'
        Wait-Favourites $window @('event_viewer', 'registry_editor')
        Invoke-ToolControl $window 'registry_editor' 'Forget'

        Open-Catalog $window
        Invoke-OpenTool $window 'services' 'services.msc'
        Invoke-ToolControl $window 'process_explorer' 'Pin'
        Return-FromCatalog $window
        Write-SystemStage 'checking Forget for a pinned and a frequently used tool'
        Wait-Favourites $window @('process_explorer', 'event_viewer', 'services')
        Invoke-ToolControl $window 'process_explorer' 'Forget'
        Invoke-ToolControl $window 'event_viewer' 'Forget'
        Wait-Favourites $window @('services')
    }
    $expected = @{ catalog = 0; launches = 5; favourites = 4; 'missing-pin' = 0 }
    if (@(Read-ActionLog $actionLog).Count -ne $expected[$Case]) { throw 'Unexpected fake launches' }
    Write-Output "PASS System $Case"
} finally {
    Remove-Item -LiteralPath $actionLog
}
