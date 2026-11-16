$ErrorActionPreference='Stop'
$panel=[IO.Path]::GetFullPath("$PSScriptRoot/../agent-corner-reactor/src/native/winui/window/panel.rs")
$backup=[IO.File]::ReadAllBytes($panel)
$env:CARGO_TARGET_DIR='C:/Users/ignat/AppData/Local/Temp/guinea-panel-build'
$env:CARGO_BUILD_JOBS='1';$env:CARGO_INCREMENTAL='0';$env:RUSTC_WRAPPER=''
try {
 Copy-Item "$PSScriptRoot/scale-validation-panel.rs" $panel -Force
 cargo build --manifest-path "$PSScriptRoot/Cargo.toml" --bin corner-native-probe --offline -j1
 if($LASTEXITCODE -ne 0){throw 'Scale probe build failed'}
} finally { [IO.File]::WriteAllBytes($panel,$backup) }
