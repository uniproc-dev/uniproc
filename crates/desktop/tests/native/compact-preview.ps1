param([Parameter(Mandatory = $true)][string]$Executable, [string]$PidFile)

$ErrorActionPreference = 'Stop'
. $env:GUINEA_UIA_HELPERS
. (Join-Path $PSScriptRoot 'compact-native.ps1')
$env:UNIPROC_NATIVE_UI_TEST = 'compact-preview'

$table = 'ui::widgets::table::view::TableMark::Scroll'
$search = 'ui::widgets::list_search::ListSearchMark::SearchField'
$open = 'ui::layouts::processes_panel::ProcessesPanelMark::OpenMainWindow'
$settings = 'ui::layouts::processes_panel::ProcessesPanelMark::Settings'

Test-Fixture $Executable $PidFile {
    param($window)
    $null = Wait-Until 'the compact processes table with live fixture rows' {
        (Find-ById $window $table) -and (Find-ByName $window 'SearchWorker.exe')
    }
    $null = Wait-Until 'the compact footer controls' {
        (Find-ById $window $search) -and (Find-ById $window $open) -and (Find-ById $window $settings)
    }
    foreach ($id in @('ui::widgets::page::PageMark::Header', 'ui::widgets::page::PageMark::Status',
        'ui::layouts::shell::ShellNav::Processes')) {
        if (Find-ById $window $id) { throw "The compact panel exposes full-window content: $id" }
    }
} -Close {
    param($window)
    Close-CompactWindow ([IntPtr]$window.Current.NativeWindowHandle)
}

Write-Output 'PASS compact preview table, footer and absence of full-window chrome'
