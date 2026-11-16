$ErrorActionPreference='Stop'
$env:CORNER_SMALL='1'
foreach($s in @('1','1.25','1.5','1.75','2','2.5')) {
 $env:CORNER_XAML_SCALE=$s
 & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot/scale-matrix.ps1" *> "$PSScriptRoot/scale-$s-run.log"
 if($LASTEXITCODE -ne 0){throw "Scale $s failed"}
}
