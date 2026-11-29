param(
    [Parameter(Mandatory = $true)][string]$Executable,
    [Parameter(Mandatory = $true)][string]$UiaHelpers,
    [switch]$ConfirmIsolatedTestSession
)

$ErrorActionPreference = 'Stop'
if (!$ConfirmIsolatedTestSession -or $env:SESSIONNAME -eq 'Services') {
    throw 'Run this scenario explicitly in an isolated interactive Windows test VM.'
}
. (Resolve-Path -LiteralPath $UiaHelpers).Path
. (Join-Path $PSScriptRoot '..\activity-helpers.ps1')
. (Join-Path $PSScriptRoot '..\action-log.ps1')

function Wait-ForManualStep([string]$Description, [scriptblock]$Read) {
    Write-Host $Description
    $deadline = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $Read) { return }
        if ($fixture.HasExited) { throw "Fixture exited while waiting for: $Description" }
        Start-Sleep -Milliseconds 250
    } while ($deadline.Elapsed.TotalSeconds -lt 90)
    throw "Timed out waiting for: $Description"
}

$env:UNIPROC_NATIVE_UI_TEST = 'activity'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Activity'
$env:UNIPROC_ACTIVITY_EXITS_ONLY = '0'
$step = [IO.Path]::GetTempFileName()
$traceLog = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_ACTIVITY_UPDATE_FILE = $step
$env:UNIPROC_NATIVE_UI_TRACE = $traceLog
$settings = 'ui::pages::settings::marks::SettingsMark::Compact'

try {
    Test-Fixture $Executable '' {
        param($window)
        $null = Wait-Until 'tool.exe before any input' { Find-ActivityText $window 'tool.exe' }
        if (Find-ActivityText $window 'tool.exe --check') { throw 'The fixture row is already expanded' }
        Wait-ForManualStep 'Click the tool.exe row with the mouse. Leave its facts open.' {
            Find-ActivityText $window 'tool.exe --check'
        }
        Wait-ForManualStep 'Click Settings in the sidebar with the mouse.' {
            (Find-ById $window $settings) -and !(Find-ById $window ($activity + 'Menu'))
        }

        $before = @(Read-ActionLog $traceLog).Count
        [IO.File]::WriteAllText($step, 'append')
        $null = Wait-Until 'the added process batch while on Settings' {
            @(Read-ActionLog $traceLog | Select-Object -Skip $before) -match '^publish\t.*WindowsProcessEvents$'
        }

        Wait-ForManualStep 'Click Activity in the sidebar with the mouse.' {
            (Find-ActivityText $window 'fixture-newer.exe') -and
                (Find-ActivityText $window 'fixture-latest.exe')
        }
        Wait-ForManualStep 'Scroll to tool.exe if needed. The facts should still be visible. Leave the row untouched.' {
            Find-ActivityText $window 'tool.exe --check'
        }
    }
    Write-Output 'PASS the Activity row stayed open after leaving and catching up on return'
} finally {
    Remove-Item -LiteralPath $step, $traceLog
}
