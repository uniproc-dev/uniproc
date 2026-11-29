param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][string]$TestComputer,
    [Parameter(Mandatory = $true)][ValidateSet('Wsl','Columns','Sections','Cancel')][string]$Case
)

$ErrorActionPreference = 'Stop'
if ($env:COMPUTERNAME -ine $TestComputer -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run in the explicitly named, interactive test VM.'
}
$model = Get-CimInstance Win32_ComputerSystem
if ("$($model.Manufacturer) $($model.Model)" -notmatch '(?i)virtual machine|vmware|virtualbox|qemu|kvm|parallels') {
    throw 'A separate Windows test VM is required.'
}
if (!$env:GUINEA_UIA_HELPERS) { throw 'Set GUINEA_UIA_HELPERS to Guinea uia.ps1' }
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot '..\action-log.ps1')

$tableStep = [IO.Path]::GetTempFileName()
$processesTableActionLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_UI_TEST = 'processes-table'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Processes'
$env:UNIPROC_PROCESSES_TABLE_STEP = $tableStep
$env:UNIPROC_NATIVE_UI_LOG = $processesTableActionLog
$mark = 'ui::pages::processes::marks::ProcessesMark::'
$settings = 'ui::pages::processes::marks::ProcessesSettingsMark::'
$initialRanks = "ranks`tNone`tNone`tNone"
$sectionNames = @('Apps', 'Background processes', 'Background processes (Microsoft)', 'Services')

function Wait-Gesture([string]$Instruction, [scriptblock]$Probe) {
    Write-Host $Instruction
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($fixture.HasExited) { throw "Fixture exited during $Instruction" }
        if (& $Probe) { return }
        Start-Sleep -Milliseconds 100
    } until ($deadline.Elapsed.TotalSeconds -ge 90)
    throw "Timed out: $Instruction"
}

function Visible($Root, [string]$Name) {
    $element = Find-ByName $Root $Name
    if ($element -and !$element.Current.IsOffscreen) { $element }
}

function Names-InOrder($Window, [string[]]$Names, [switch]$Horizontal) {
    $ordered = foreach ($name in $Names) {
        $element = Visible $Window $name
        if (!$element) { return }
        $box = $element.Current.BoundingRectangle
        if ($Horizontal) { @{ Name = $name; Position = $box.Left } }
        else { @{ Name = $name; Position = $box.Top } }
    }
    ($ordered | Sort-Object { $_.Position } | ForEach-Object { $_.Name }) -join '|'
}

function Read-Selection($Window) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
    foreach ($text in $Window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        $current = $text.Current
        if (!$current.IsOffscreen -and $current.Name.StartsWith('Selected:')) {
            $current.Name -replace '[\u2066-\u2069]', ''
        }
    }
}

function Last-Ranks {
    Read-ActionLog $processesTableActionLog | Where-Object { $_ -like "ranks`t*" } | Select-Object -Last 1
}

function Assert-Aligned($Window, [string[]]$Names) {
    $left = @(foreach ($name in $Names) {
        $element = Visible $Window $name
        if (!$element) { throw "Cannot measure '$name'" }
        $element.Current.BoundingRectangle.Left
    })
    if (($left | Measure-Object -Maximum).Maximum - ($left | Measure-Object -Minimum).Minimum -gt 1) {
        throw "Names are not aligned: [$Names] at [$left]"
    }
}

try {
    [IO.File]::WriteAllText($tableStep, 'base')
    Test-Fixture $Executable '' {
        param($window)
        $pattern = $window.GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern)
        $pattern.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Maximized)
        $null = Wait-Until 'Notepad' { Visible $window 'notepad.exe' }
        $null = Wait-Until 'initial settings ranks' { (Last-Ranks) -ceq $initialRanks }
        if ($window.Current.Name -ne 'Uniproc native UI test') { throw 'Unexpected fixture window' }
        switch ($Case) {
            'Wsl' {
                Write-Host 'Check that the base status bar has three color segments and none for zero kernel processes.'
                $null = Read-Host 'Confirm the initial observation with Enter before loading WSL'
                [IO.File]::WriteAllText($tableStep, 'wsl')
                $null = Wait-Until 'the grouped WSL and Ubuntu rows' {
                    (Find-ById $window "${mark}WslNotes") -and (Visible $window 'Ubuntu')
                }
                if (Visible $window 'vmmemWSL') { throw 'The VM should be represented by the WSL heading' }
                $heading = Find-ById $window "${mark}WslNotes"
                $ubuntu = Visible $window 'Ubuntu'
                $nextSection = Visible $window 'Background processes (Microsoft)'
                if (!$nextSection -or
                    $heading.Current.BoundingRectangle.Top -ge $ubuntu.Current.BoundingRectangle.Top -or
                    $ubuntu.Current.BoundingRectangle.Top -ge $nextSection.Current.BoundingRectangle.Top) {
                    throw 'Unexpected WSL section order'
                }
                Write-Host 'Check four status segments now. Hover WSL to see the three notes about the VM, rows and memory.'
                Wait-Gesture 'Click Ubuntu directly on its chevron once.' {
                    (Names-InOrder $window @('Ubuntu', 'bash', 'cupsd', 'init')) -ceq 'Ubuntu|bash|cupsd|init'
                }
                if (Read-Selection $window) { throw 'Opening a distribution selected a process' }
                Assert-Aligned $window @('Ubuntu', 'bash', 'init', 'notepad.exe')
                Wait-Gesture 'Open Chrome with its chevron and confirm a Windows member is indented relative to Ubuntu.' {
                    $condition = [System.Windows.Automation.PropertyCondition]::new(
                        [System.Windows.Automation.AutomationElement]::NameProperty, 'chrome.exe')
                    $left = $ubuntu.Current.BoundingRectangle.Left
                    @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition) |
                        Where-Object { !$_.Current.IsOffscreen -and $_.Current.BoundingRectangle.Left -gt $left + 1 }).Count -gt 0
                }
                Wait-Gesture 'Click Ubuntu on its chevron again.' {
                    !(Visible $window 'init') -and !(Visible $window 'cupsd')
                }
                Wait-Gesture 'Open Ubuntu again and right-click init.' {
                    (Read-Selection $window) -contains 'Selected: init | PID 1 | Ubuntu'
                }
                $end = Find-ById $window "${mark}EndTask"
                if (!$end -or $end.Current.IsEnabled -or (Find-ById $window "${mark}MenuProperties")) {
                    throw 'Linux-only selection offered process actions'
                }
                Wait-Gesture 'Click Windows Notepad, whose PID matches the Linux global PID.' {
                    (Read-Selection $window) -contains 'Selected: notepad.exe | PID 10'
                }
                Wait-Gesture 'Click bash.' {
                    (Read-Selection $window) -contains 'Selected: bash | PID 2 | Ubuntu'
                }
                Wait-Gesture 'Click the page title outside the table.' { !(Read-Selection $window) }
                Invoke-Element (Wait-Until 'Processes settings' { Find-ById $window "${mark}OpenSettings" })
                $toggle = Wait-Until 'category grouping switch' { Find-ById $window "${settings}GroupByType" }
                $toggle.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
                Invoke-Element (Wait-Until 'Processes breadcrumb' { Find-ById $window "${settings}Back" })
                $null = Wait-Until 'a collapsed VM row without category grouping' {
                    (Visible $window 'vmmemWSL') -and !(Visible $window 'Ubuntu')
                }
                Wait-Gesture 'Click the VM row to select it, then use its chevron to open it.' {
                    (Names-InOrder $window @('vmmemWSL', 'Ubuntu')) -ceq 'vmmemWSL|Ubuntu' -and
                        (Read-Selection $window) -contains 'Selected: vmmemWSL | PID 70'
                }
                Assert-Aligned $window @('vmmemWSL', 'Ubuntu', 'notepad.exe')
                Wait-Gesture 'Open Ubuntu under the VM.' {
                    (Names-InOrder $window @('Ubuntu', 'bash', 'cupsd', 'init')) -ceq 'Ubuntu|bash|cupsd|init'
                }
                Assert-Aligned $window @('Ubuntu', 'init')
                Wait-Gesture 'Close the VM through its chevron.' { !(Visible $window 'Ubuntu') }
            }
            'Columns' {
                $header = Find-ById $window 'ui::widgets::table::view::TableMark::ColumnsHeader'
                if (!$header) { $header = $window }
                $before = Names-InOrder $header @('Name','CPU','Memory','Network','Disk','GPU') -Horizontal
                if ($before -cne 'Name|CPU|Memory|Network|Disk|GPU') { throw "Unexpected header order $before" }
                $sortOrder = Names-InOrder $window @('chrome.exe', 'cmd.exe', 'idle.exe')
                if ($sortOrder -cne 'chrome.exe|cmd.exe|idle.exe') { throw "Unexpected CPU sort order $sortOrder" }
                Wait-Gesture 'Drag the CPU header past Memory. Use the label, away from the resize edge.' {
                    (Names-InOrder $header @('Name','CPU','Memory','Network','Disk','GPU') -Horizontal) -ceq
                        'Name|Memory|CPU|Network|Disk|GPU' -and
                        (Last-Ranks) -ceq "ranks`tSome(1)`tSome(2)`tNone"
                }
                if ((Names-InOrder $window @('chrome.exe', 'cmd.exe', 'idle.exe')) -cne $sortOrder) {
                    throw 'Dragging the header also changed the sort'
                }
                Write-Host 'Check that the Notepad memory and CPU cells also follow the new column order.'
            }
            'Sections' {
                if ((Names-InOrder $window $sectionNames) -cne ($sectionNames -join '|')) { throw 'Unexpected initial order' }
                Wait-Gesture 'Drag the Apps heading below Services and release.' {
                    (Names-InOrder $window $sectionNames) -ceq 'Background processes|Background processes (Microsoft)|Services|Apps' -and
                        (Last-Ranks) -ceq "ranks`tNone`tNone`tSome(6)" -and
                        (Visible $window 'notepad.exe')
                }
                Write-Host 'Check that the drop line disappeared and no other heading moved relative to its neighbours.'
                Wait-Gesture 'Click Apps to collapse it.' { !(Visible $window 'notepad.exe') }
            }
            'Cancel' {
                Wait-Gesture 'Move the pressed Apps heading only a pixel or two, then release.' {
                    !(Visible $window 'notepad.exe')
                }
                if ((Names-InOrder $window $sectionNames) -cne ($sectionNames -join '|') -or
                    (Last-Ranks) -cne $initialRanks) {
                    throw 'The small movement reordered a section'
                }
                Wait-Gesture 'Click Apps once to expand it.' { Visible $window 'notepad.exe' }
                Write-Host 'Start dragging Apps until the drop line appears; take capture away by switching to another window before release.'
                Write-Host 'Switch back, check that the line is gone, and confirm the canceled drag at the terminal.'
                if ((Read-Host 'Enter CANCELED only after observing the drop line and its disappearance') -cne 'CANCELED') {
                    throw 'Pointer cancellation was not observed'
                }
                if ((Names-InOrder $window $sectionNames) -cne ($sectionNames -join '|') -or
                    (Last-Ranks) -cne $initialRanks -or !(Visible $window 'notepad.exe')) {
                    throw 'The canceled drag changed the section order, saved ranks or expansion'
                }
                Wait-Gesture 'Return to the fixture and click Apps once to collapse it.' { !(Visible $window 'notepad.exe') }
            }
        }
        if ((Read-Host 'Enter PASS if all requested visual checks passed') -cne 'PASS') { throw 'Visual checks failed' }
    }
    Write-Output "PASS Processes table $Case"
} finally {
    Remove-Item -LiteralPath $tableStep, $processesTableActionLog
}
