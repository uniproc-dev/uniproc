param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_NATIVE_UI_TEST = 'splash'
$env:UNIPROC_NATIVE_UI_ROUTE = 'Services'
$step = [IO.Path]::GetTempFileName()
$env:UNIPROC_NATIVE_SPLASH_STEP = $step
$mark = 'ui::layouts::splash::SplashMark::'
$services = 'ui::pages::services::marks::ServicesMark::OpenSettings'
$serviceName = 'Uniproc Process Monitor'
$serviceQuote = "$([char]0x201c)$serviceName$([char]0x201d)"

function Read-Trouble($Window, [string]$Name) {
    $reason = Find-ById $Window "$mark$Name"
    if ($reason) { $reason.Current.Name -replace '[\u2068\u2069]', '' }
}

function Wait-ForOffer($Window) {
    $null = Wait-Until 'the slow startup text' {
        Find-ByName $Window 'Starting is taking longer than usual'
    }
    Wait-Until 'the in-process monitor button' { Find-ById $Window "${mark}OpenInProcess" }
}

function Wait-ForServices($Window) {
    $null = Wait-Until 'the Services page without the startup overlay' {
        (Find-ById $Window $services) -and !(Find-ById $Window "${mark}OpenInProcess")
    }
}

function Connect-Service {
    [IO.File]::WriteAllText($step, 'connect')
}

try {
    $env:UNIPROC_NATIVE_SPLASH_MODE = 'offline'
    Test-Fixture $Executable $PidFile {
        param($window)
        if (Find-ById $window "${mark}OpenInProcess") { throw 'The in-process offer is immediate' }
        $null = Wait-ForOffer $window
        if (Find-ById $window "${mark}Unreachable") { throw 'The service is already labelled unreachable' }
        $expected = "Can$([char]0x2019)t connect to the $serviceQuote service"
        $reason = Wait-Until 'the service becomes unreachable' { Read-Trouble $window 'Unreachable' }
        if ($reason -cne $expected) { throw "Unexpected service status $reason" }
        Start-Sleep -Milliseconds 3250
        if ((Read-Trouble $window 'Unreachable') -cne $expected) {
            throw 'A retry removed the unreachable service message'
        }
        Connect-Service
        Wait-ForServices $window
    }

    [IO.File]::WriteAllText($step, '')
    $env:UNIPROC_NATIVE_SPLASH_MODE = 'outdated'
    Test-Fixture $Executable $PidFile {
        param($window)
        $null = Wait-ForOffer $window
        $reason = Wait-Until 'the outdated service message' { Read-Trouble $window 'Outdated' }
        if ($reason -cne "The $serviceQuote service is older than this Uniproc. Update it.") {
            throw "Unexpected service status $reason"
        }
        if (Find-ById $window "${mark}Unreachable") { throw 'The outdated service is labelled unreachable' }
        Connect-Service
        Wait-ForServices $window
    }

    [IO.File]::WriteAllText($step, '')
    $env:UNIPROC_NATIVE_SPLASH_MODE = 'in-process'
    Test-Fixture $Executable $PidFile {
        param($window)
        Invoke-Element (Wait-ForOffer $window)
        Wait-ForServices $window
    }

    [IO.File]::WriteAllText($step, '')
    $env:UNIPROC_NATIVE_SPLASH_MODE = 'refused'
    Test-Fixture $Executable $PidFile {
        param($window)
        Invoke-Element (Wait-ForOffer $window)
        $null = Wait-Until 'the retained in-process offer after declining elevation' {
            $button = Find-ById $window "${mark}OpenInProcess"
            $button -and $button.Current.IsEnabled -and !(Find-ById $window "${mark}InProcessError")
        }
        Connect-Service
        Wait-ForServices $window
    }

    [IO.File]::WriteAllText($step, '')
    $env:UNIPROC_NATIVE_SPLASH_MODE = 'failed'
    Test-Fixture $Executable $PidFile {
        param($window)
        Invoke-Element (Wait-ForOffer $window)
        $null = Wait-Until 'the in-process start error' { Find-ById $window "${mark}InProcessError" }
        Connect-Service
        Wait-ForServices $window
    }

    Write-Output 'PASS delayed startup offer, service diagnostics, in-process monitor, and reconnect after failure'
} finally {
    Remove-Item -LiteralPath $step
}
