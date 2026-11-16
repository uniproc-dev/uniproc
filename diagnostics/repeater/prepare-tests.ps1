param([string]$GuineaRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../../guinea')))
$ErrorActionPreference = 'Stop'
$workspace = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$source = Join-Path $GuineaRoot 'target/early-guinea-winui'
$destination = Join-Path $workspace 'target/repeater-guinea-winui'
$files = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'harness-files.json') -Raw | ConvertFrom-Json
foreach ($file in $files) {
    if ((Get-FileHash -LiteralPath (Join-Path $source $file.Path)).Hash -ne $file.Base) {
        throw "Frozen harness source changed: $($file.Path)"
    }
}
if (Test-Path -LiteralPath $destination) {
    foreach ($file in $files) {
        if ((Get-FileHash -LiteralPath (Join-Path $destination $file.Path)).Hash -ne $file.Patched) {
            throw "Consumer test adapter changed: $($file.Path)"
        }
    }
    return
}
New-Item -ItemType Directory -Path $destination | Out-Null
Copy-Item -LiteralPath (Join-Path $source 'src'),(Join-Path $source 'Cargo.toml') -Destination $destination -Recurse
git -C $workspace apply --ignore-space-change --directory=target/repeater-guinea-winui (Join-Path $PSScriptRoot 'harness.patch')
if ($LASTEXITCODE -ne 0) { throw 'Applying the test harness patch failed.' }
foreach ($file in $files) {
    $path = Join-Path $destination $file.Path
    $text = [IO.File]::ReadAllText($path).Replace("`r`n", "`n")
    if ($file.Newline -eq 'CRLF') { $text = $text.Replace("`n", "`r`n") }
    [IO.File]::WriteAllText($path, $text, [Text.UTF8Encoding]::new($false))
    if ((Get-FileHash -LiteralPath (Join-Path $destination $file.Path)).Hash -ne $file.Patched) {
        throw "Consumer test adapter hash mismatch: $($file.Path)"
    }
}
