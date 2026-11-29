param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
$env:UNIPROC_PROFILE_VERIFY_CELLS = '1'
$report = [IO.Path]::GetTempFileName()
$env:UNIPROC_PROFILE_REPORT = $report
$stdout = [IO.Path]::GetTempFileName()
$stderr = [IO.Path]::GetTempFileName()
$fixture = $null

try {
    $start = @{
        FilePath = (Resolve-Path -LiteralPath $Executable).Path
        NoNewWindow = $true
        PassThru = $true
        RedirectStandardOutput = $stdout
        RedirectStandardError = $stderr
    }
    $fixture = Start-Process @start
    $null = $fixture.Handle
    if ($PidFile) { Set-Content -LiteralPath $PidFile -Value $fixture.Id }
    $window = Wait-Until 'the Processes rendering probe window' {
        $fixture.Refresh()
        if ($fixture.MainWindowHandle -ne [IntPtr]::Zero) {
            [System.Windows.Automation.AutomationElement]::FromHandle($fixture.MainWindowHandle)
        }
    }
    $null = Wait-Until 'the header-only CPU sample' { Find-ByName $window '31.5%' }
    $null = Wait-Until 'one process showing its changed CPU sample' { Find-ByName $window '35.0%' }
    if (!$fixture.WaitForExit(15000)) { throw 'The construction probe did not finish' }
    if ($fixture.ExitCode -ne 0) { throw "The construction probe exited with code $($fixture.ExitCode)" }
    if (!(Select-String -LiteralPath $stdout -SimpleMatch 'PASS Processes native row and cell constructions')) {
        throw 'The executable did not run its row and cell assertions'
    }
    Get-Content -LiteralPath "$report.spans.csv" | Where-Object {
        $_ -match '^case,span,' -or $_ -match 'processes_probe\.(row_view|cell_view),'
    }
} finally {
    if ($fixture -and !$fixture.HasExited) {
        $fixture.Kill()
        $null = $fixture.WaitForExit(5000)
    }
    Get-Content -LiteralPath $stdout, $stderr -ErrorAction Continue
    Remove-Item -LiteralPath $stdout, $stderr, $report, "$report.spans.csv" -ErrorAction SilentlyContinue
}
